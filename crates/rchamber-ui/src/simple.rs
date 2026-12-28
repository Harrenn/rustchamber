use crate::app::RustChamber;
use eframe::egui::{self, Ui};
use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Write},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};
const NEON: &str = "gemini-pro-orchestrator-neon";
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
    pub session: String,
    pub message: String,
    pub result: String,
    policy: &'static str,
    stop: Arc<AtomicBool>,
    rx: Option<mpsc::Receiver<String>>,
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
        *self = Self {
            session: sid,
            message: id,
            result: String::new(),
            policy: match permissions
                .as_ref()
                .and_then(|v| v.get("mode"))
                .and_then(|v| v.as_str())
            {
                Some("auto") => "Auto · sandbox only",
                Some("ask" | "") | None => "Ask · review required",
                _ => "Safety · sandbox only",
            },
            stop: stop.clone(),
            rx: Some(rx),
            thread: None,
        };
        self.thread = Some(std::thread::spawn(move || {
            let answer = execute(&dir, &plan, permissions, stop)
                .unwrap_or_else(|e| format!("AGY stopped: {e}"));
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
                Ok(text) => {
                    if text.starts_with("AGY stopped:") {
                        self.message.clear();
                    }
                    self.result = text;
                    self.rx = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.result = "AGY disconnected".into();
                    self.rx = None;
                }
                _ => {
                    ui.horizontal_wrapped(|ui| {
                        ui.spinner();
                        ui.label(format!("Neon Orchestrator · Plan · {}", self.policy));
                        if ui.button("Stop").clicked() {
                            self.stop.store(true, Ordering::SeqCst);
                        }
                    });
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
) -> Result<String, String> {
    let bridge = std::path::PathBuf::from(
        std::env::var_os("RCHAMBER_AGY_BRIDGE_DIR").ok_or("Missing AGY bridge")?,
    );
    let input = payload(dir, plan, permissions);
    run_bridge(&bridge, input, stop)
}
fn run_bridge(
    bridge: &std::path::Path,
    input: String,
    stop: Arc<AtomicBool>,
) -> Result<String, String> {
    use std::process::{Command, Stdio};
    let mut cmd = Command::new(bridge.join("bun"));
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    cmd.env_clear();
    for key in ["PATH", "HOME", "TMPDIR", "LANG"] {
        if let Some(v) = std::env::var_os(key) {
            cmd.env(key, v);
        }
    }
    let mut child = cmd
        .arg("bridge.mjs")
        .current_dir(bridge)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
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
    if let Some(err) = data["error"].as_str() {
        return Err(err.into());
    }
    data["text"]
        .as_str()
        .filter(|t| !t.trim().is_empty())
        .map(String::from)
        .ok_or("empty response".into())
}
#[cfg(test)]
mod tests {
    use super::*;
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
