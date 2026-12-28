use crate::app::RustChamber;
use eframe::egui::{self, Ui};
use serde::{Deserialize, Serialize};
use std::{
    io::{BufRead, BufReader, Read, Write},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};
const NEON: &str = "gemini-pro-orchestrator-neon";
mod continuation;
use continuation::{Continuation, Outcome};
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub agy: bool,
    pub normal: String,
    pub model: String,
    pub limit: u8,
    pub neon_plan: bool,
    pub safety: String,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            agy: true,
            normal: String::new(),
            model: "gemini-helium-medium".into(),
            limit: 3,
            neon_plan: false,
            safety: "chat".into(),
        }
    }
}
impl Options {
    pub fn for_chat<'a>(&'a self, chat: Option<&rchamber_app::Chat>) -> std::borrow::Cow<'a, Self> {
        let Some(meta) = chat
            .and_then(|c| c.session.metadata.as_ref())
            .and_then(|v| v.get("rchamberContinuation"))
        else {
            return std::borrow::Cow::Borrowed(self);
        };
        let mut local = self.clone();
        local.agy = false;
        if let Some(worker) = meta["worker"].as_str() {
            local.normal = worker.into();
        }
        std::borrow::Cow::Owned(local)
    }
    pub fn worker(&self) -> &str {
        if self.agy { &self.model } else { &self.normal }
    }
    pub fn prompt(&self, text: &str, swarm: bool, plan: bool) -> String {
        if !swarm || self.worker().trim().is_empty() || plan || text.trim_start().starts_with('/') {
            return text.into();
        }
        let tool = if self.agy {
            "AGY (agy tool)"
        } else {
            "Normal (subagent tool)"
        };
        format!(
            "{text}\n\n[Swarm for this turn only] I authorize parallel delegation using {tool}, up to {} concurrent workers. I explicitly select model {} for workers. No nested delegation. If the skill or model is unavailable, tell me.",
            self.limit.clamp(1, 16),
            self.worker()
        )
    }
}
pub fn settings(ui: &mut Ui, app: &mut RustChamber) {
    let s = &mut app.settings.simple;
    let mut changed = false;
    ui.strong("Swarm");
    ui.horizontal_wrapped(|ui| {
        changed |= ui.selectable_value(&mut s.agy, true, "AGY").changed();
        changed |= ui.selectable_value(&mut s.agy, false, "Normal").changed();
    });
    changed |= ui
        .add(egui::Slider::new(&mut s.limit, 1..=16).text("Maximum parallel workers"))
        .changed();
    if s.agy {
        egui::ComboBox::from_id_salt("agy-worker")
            .selected_text(&s.model)
            .show_ui(ui, |ui| {
                for key in [
                    "gemini-helium-low",
                    "gemini-helium-medium",
                    "gemini-helium-high",
                    "gemini-helium-xhigh",
                    "gemini-4-neon-low",
                    "gemini-4-neon-medium",
                    "gemini-4-neon-high",
                    "gemini-4-neon-xhigh",
                    NEON,
                    "gemini-pro-orchestrator",
                ] {
                    changed |= ui.selectable_value(&mut s.model, key.into(), key).changed();
                }
            });
    } else {
        let id = ui.scope_id().with("worker-search");
        let mut filter = ui
            .ctx()
            .data_mut(|d| d.get_temp::<String>(id))
            .unwrap_or_default();
        egui::ComboBox::from_id_salt("normal-worker")
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .selected_text(if s.normal.is_empty() {
                "Choose a model (required)"
            } else {
                &s.normal
            })
            .show_ui(ui, |ui| {
                ui.add(egui::TextEdit::singleline(&mut filter).hint_text("Search models"));
                for m in app.model.enabled_models() {
                    let key = format!("{}/{}", m.provider_id, m.id);
                    if format!("{key} {}", m.name)
                        .to_lowercase()
                        .contains(&filter.to_lowercase())
                        && ui.selectable_label(key == s.normal, &key).clicked()
                    {
                        s.normal = key;
                        changed = true;
                        filter.clear();
                        ui.close();
                    }
                }
            });
        ui.ctx().data_mut(|d| d.insert_temp(id, filter));
    }
    ui.add_space(8.);
    ui.strong("Safety reviewer");
    egui::ComboBox::from_id_salt("safety-reviewer")
        .selected_text(match s.safety.as_str() {
            "chat" => "Current chat model",
            "jev" => "Jev · OpenCode Zen",
            model => model.trim_start_matches("model:"),
        })
        .show_ui(ui, |ui| {
            changed |= ui
                .selectable_value(&mut s.safety, "chat".into(), "Current chat model")
                .changed();
            changed |= ui
                .selectable_value(&mut s.safety, "jev".into(), "Jev · OpenCode Zen")
                .changed();
            for m in app.model.enabled_models() {
                let key = format!("{}/{}", m.provider_id, m.id);
                changed |= ui
                    .selectable_value(&mut s.safety, format!("model:{key}"), key)
                    .changed();
            }
        });
    ui.weak("Safety sends action details to this reviewer. Select Safety in the composer to apply your choice. Uncertain requests stay in chat.");
    ui.add_space(8.);
    ui.strong("Plan");
    ui.horizontal_wrapped(|ui| {
        changed |= ui
            .selectable_value(&mut s.neon_plan, false, "Normal")
            .changed();
        changed |= ui
            .selectable_value(&mut s.neon_plan, true, "AGY · Neon Orchestrator")
            .changed();
    });
    ui.weak("Use the Plan agent as usual. AGY adds an Implement button to the latest plan and bypasses Swarm.");
    if changed {
        app.settings.save();
    }
}
#[derive(Default)]
pub struct Run {
    pub(super) recovery: Option<Continuation>,
    activity: Arc<Mutex<String>>,
    started: Option<Instant>,
    pub session: String,
    pub message: String,
    pub result: String,
    policy: &'static str,
    stop: Arc<AtomicBool>,
    rx: Option<mpsc::Receiver<Outcome>>,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl Drop for Run {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(job) = self.thread.take() {
            let _ = job.join();
        }
    }
}
impl Run {
    pub fn running(&self) -> bool {
        self.rx.is_some()
    }
    pub fn start(
        &mut self,
        ctx: egui::Context,
        sid: String,
        id: String,
        dir: String,
        plan: String,
        permissions: Option<serde_json::Value>,
    ) {
        if self.running() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let activity = Arc::new(Mutex::new("Sending approved plan".to_owned()));
        *self = Self {
            recovery: None,
            activity: activity.clone(),
            started: Some(Instant::now()),
            session: sid,
            message: id,
            result: String::new(),
            policy: match permissions
                .as_ref()
                .and_then(|v| v.get("mode"))
                .and_then(|v| v.as_str())
            {
                Some("auto") => "Auto · AGY YOLO unless restricted by session rules",
                Some("ask" | "") | None => "Ask · review required",
                _ => "Safety · sandbox only",
            },
            stop: stop.clone(),
            rx: Some(rx),
            thread: None,
        };
        self.thread = Some(std::thread::spawn(move || {
            let mut answer = execute(&dir, &plan, permissions, stop, activity)
                .unwrap_or_else(|e| Outcome::Failed(e));
            if let Outcome::Recoverable(card) = &mut answer {
                card.capture(&plan, dir);
            }
            let _ = tx.send(answer);
            ctx.request_repaint();
        }));
    }
    pub fn render(&mut self, ui: &mut Ui, sid: &str) {
        if self.session != sid {
            return;
        }
        if let Some(rx) = &self.rx {
            match rx.try_recv() {
                Ok(outcome) => {
                    match outcome {
                        Outcome::Done(text) => self.result = text,
                        Outcome::Failed(error) => {
                            self.message.clear();
                            self.result = format!("AGY stopped: {error}");
                        }
                        Outcome::Recoverable(card) => {
                            self.message.clear();
                            self.recovery = Some(card);
                        }
                    }
                    self.rx = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.result = "AGY disconnected".into();
                    self.rx = None;
                }
                _ => {
                    ui.ctx().request_repaint_after(Duration::from_millis(500));
                    let seconds = self
                        .started
                        .map(|s| s.elapsed().as_secs())
                        .unwrap_or_default();
                    let status = self.activity.lock().unwrap().clone();
                    // The chat scroll area can offer an unbounded vertical extent.
                    // Reserve one control row so bottom-follow keeps the plan visible.
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), ui.spacing().interact_size.y.max(24.)),
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            if ui.button("Stop").clicked() {
                                self.stop.store(true, Ordering::SeqCst);
                            }
                            ui.monospace(format!("{}:{:02}", seconds / 60, seconds % 60));
                            ui.with_layout(
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    let line = format!("Neon Orchestrator · {status}");
                                    ui.add(egui::Label::new(&line).truncate())
                                        .on_hover_text(format!("{line} · {}", self.policy));
                                },
                            );
                        },
                    );
                }
            }
        }
        if !self.result.is_empty() {
            ui.strong("Neon Orchestrator");
            ui.label(&self.result);
            if ui.small_button("Copy result").clicked() {
                ui.ctx().copy_text(self.result.clone());
            }
        }
    }
}
fn payload(dir: &str, plan: &str, permissions: Option<serde_json::Value>) -> String {
    serde_json::json!({"permissions":permissions,"directory":dir,"model":NEON,"timeout":0,"prompt":format!("Implement the user-approved plan below in this workspace. Inspect existing work, preserve unrelated changes, verify results and report them.\n{plan}")}).to_string()
}
fn execute(
    dir: &str,
    plan: &str,
    permissions: Option<serde_json::Value>,
    stop: Arc<AtomicBool>,
    activity: Arc<Mutex<String>>,
) -> Result<Outcome, String> {
    let bridge = std::path::PathBuf::from(
        std::env::var_os("RCHAMBER_AGY_BRIDGE_DIR").ok_or("Missing AGY bridge")?,
    );
    let input = payload(dir, plan, permissions);
    run_bridge(&bridge, input, stop, activity)
}
fn run_bridge(
    bridge: &std::path::Path,
    input: String,
    stop: Arc<AtomicBool>,
    activity: Arc<Mutex<String>>,
) -> Result<Outcome, String> {
    use std::process::{Command, Stdio};
    let mut cmd = Command::new(bridge.join("bun"));
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    cmd.env_clear();
    for key in ["PATH", "HOME", "TMPDIR", "LANG", "RCHAMBER_AGY_SETTINGS"] {
        if let Some(v) = std::env::var_os(key) {
            cmd.env(key, v);
        }
    }
    let mut child = cmd
        .arg("bridge.mjs")
        .current_dir(bridge)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if let Some(label) = line.strip_prefix("RCH_STATUS ") {
                *activity.lock().unwrap() = label.chars().take(160).collect();
            }
        }
    });
    std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let output = std::thread::spawn(move || {
        let mut buf = String::new();
        stdout.take(1_048_576).read_to_string(&mut buf).map(|_| buf)
    });
    loop {
        if stop.load(Ordering::SeqCst) {
            #[cfg(unix)]
            let _ = Command::new("/bin/kill")
                .args(["-KILL", &format!("-{}", child.id())])
                .status();
            let _ = child.kill();
            let _ = child.wait();
            return Err("cancelled; partial edits may exist".into());
        }
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            if !status.success() {
                return Err(format!("bridge exit {status}"));
            }
            break;
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    let result = output
        .join()
        .map_err(|_| "reader failed")?
        .map_err(|e| e.to_string())?;
    let data: serde_json::Value = serde_json::from_str(&result).map_err(|_| "invalid response")?;
    if let Some(card) = Continuation::from_failure(&data) {
        return Ok(Outcome::Recoverable(card));
    }
    if let Some(err) = data["error"].as_str() {
        return Err(err.into());
    }
    data["text"]
        .as_str()
        .filter(|t| !t.trim().is_empty())
        .map(|s| Outcome::Done(s.into()))
        .ok_or("empty response".into())
}
pub fn swarm_status(ui: &mut Ui, sid: &str) {
    let Some(base) = std::env::var_os("RCHAMBER_AGY_STATUS_DIR") else {
        return;
    };
    if !sid.starts_with("ses_")
        || !sid
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
    {
        return;
    }
    let key = egui::Id::unique(("agy-worker-status", sid));
    let cached = ui.ctx().data(|d| d.get_temp::<(Instant, String)>(key));
    let line = if let Some((checked, line)) = cached
        && checked.elapsed() < Duration::from_millis(480)
    {
        line
    } else {
        let line = worker_line(&std::path::PathBuf::from(base).join(sid));
        ui.ctx()
            .data_mut(|d| d.insert_temp(key, (Instant::now(), line.clone())));
        line
    };
    if !line.is_empty() {
        ui.add(egui::Label::new(&line).truncate())
            .on_hover_text(line);
    }
    ui.ctx().request_repaint_after(Duration::from_millis(500));
}

fn worker_line(dir: &std::path::Path) -> String {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return String::new();
    };
    let mut groups = std::collections::BTreeMap::new();
    let mut age = 0;
    let mut count = 0;
    let mut last = String::new();
    for entry in entries.flatten().take(64) {
        if entry.path().extension().and_then(|v| v.to_str()) != Some("json")
            || !entry.file_type().is_ok_and(|t| t.is_file())
        {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        if meta.len() > 1024
            || !meta
                .modified()
                .is_ok_and(|t| t.elapsed().unwrap_or_default().as_secs() < 30)
        {
            continue;
        }
        let Ok(bytes) = std::fs::read(entry.path()) else {
            continue;
        };
        let Ok((label, elapsed)) = serde_json::from_slice::<(String, u64)>(&bytes) else {
            continue;
        };
        age = age.max(
            elapsed.saturating_add(
                meta.modified()
                    .unwrap()
                    .elapsed()
                    .unwrap_or_default()
                    .as_secs(),
            ),
        );
        *groups
            .entry(
                label
                    .split_whitespace()
                    .next()
                    .unwrap_or("Working")
                    .to_lowercase(),
            )
            .or_insert(0) += 1;
        last = label;
        count += 1;
    }
    if count == 0 {
        return String::new();
    }
    let summary = if count == 1 {
        last
    } else {
        groups
            .into_iter()
            .map(|(k, n)| format!("{n} {k}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    format!(
        "AGY Swarm · {count} active · {summary} · {}:{:02}",
        age / 60,
        age % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn neon_running_keeps_chat_visible() {
        let ctx = egui::Context::default();
        let (tx, rx) = mpsc::channel();
        let mut run = Run::default();
        run.rx = Some(rx);
        run.session = "session".into();
        run.started = Some(Instant::now());
        for width in [320., 720.] {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 500.),
                )),
                ..Default::default()
            };
            for status in [
                "Sending approved plan",
                "Reading a very long file name with spaces that must truncate.rs",
            ] {
                *run.activity.lock().unwrap() = status.into();
                let _ = ctx.run_ui(input.clone(), |ui| {
                    egui::ScrollArea::vertical()
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            ui.label("Approved plan");
                            ui.button("Implement with Neon Orchestrator")
                                .on_hover_text("test");
                            let top = ui.cursor().top();
                            run.render(ui, "session");
                            let height = ui.cursor().top() - top;
                            assert!(
                                (12.0..=44.0).contains(&height),
                                "progress row height: {height}"
                            );
                            assert!(ui.min_rect().width() <= width + 1.);
                        });
                });
            }
        }
        tx.send(Outcome::Done("Completed".into())).unwrap();
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| run.render(ui, "session"));
        assert!(!run.running());
        assert_eq!(run.result, "Completed");
    }
    #[test]
    fn worker_status_replaces_and_groups() {
        let dir = std::env::temp_dir().join(format!("rch-workers-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("1.json"), r#"["Reading a.rs",12]"#).unwrap();
        assert!(worker_line(&dir).contains("Reading a.rs"));
        std::fs::write(dir.join("1.json"), r#"["Editing a.rs",13]"#).unwrap();
        std::fs::write(dir.join("2.json"), r#"["Reading b.rs",4]"#).unwrap();
        assert!(worker_line(&dir).contains("2 active · 1 editing, 1 reading"));
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(worker_line(&dir).is_empty());
    }
    #[test]
    fn direct_plan_ignores_swarm() {
        let data: serde_json::Value = serde_json::from_str(&payload(
            "/project",
            "test plan",
            Some(serde_json::json!([{"effect":"deny"}])),
        ))
        .unwrap();
        assert_eq!(data["permissions"][0]["effect"], "deny");
        assert_eq!(data["model"], "gemini-pro-orchestrator-neon");
        assert_eq!(data["timeout"], 0);
        assert_eq!(data["directory"], "/project");
        assert!(data["prompt"].as_str().unwrap().ends_with("test plan"));
        assert!(!data.to_string().contains("swarm"));
    }
    #[test]
    fn modes() {
        let mut s = Options::default();
        assert_eq!(s.worker(), "gemini-helium-medium");
        assert_eq!(s.prompt("test", false, false), "test");
        assert_eq!(s.prompt("test", true, true), "test");
        assert_eq!(s.prompt("/fast", true, false), "/fast");
        s.agy = false;
        assert_eq!(s.worker(), "");
        s.normal = "mock/qa".into();
        s.limit = 5;
        let t = s.prompt("test", true, false);
        assert!(
            t.contains("5 concurrent")
                && t.contains("mock/qa")
                && t.contains("Swarm for this turn only")
        );
    }
}
