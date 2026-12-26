//! Worker events never render in the composer. The panel has its own scroll state.
use eframe::egui::{self, Ui};
use rchamber_app::{Action, AppModel, state::SquadActivity};

pub fn show(
    root: &mut Ui,
    model: &mut AppModel,
    terminal: &mut bool,
    space: f32,
) -> (bool, Option<Action>) {
    if !model.worker_open {
        return (false, None);
    }
    let Some(sid) = model.active_id().map(str::to_owned) else {
        return (false, None);
    };
    let Some(a) = model.squad_activity.get_mut(&sid) else {
        return (false, None);
    };
    let run = model
        .swarm_run
        .as_deref()
        .filter(|_| model.squad_session.as_ref() == Some(&sid));
    let mut action = None;
    let wide = space >= 710.0;
    let needs_reply = (run.is_some() && model.swarm_approval.is_some())
        || model
            .active
            .as_ref()
            .is_some_and(|chat| !chat.pending.is_empty());
    if needs_reply {
        a.expanded = false;
        if !wide {
            return (false, None);
        }
    }
    let large = a.expanded || !wide;
    let mut render = |ui: &mut Ui| {
        egui::Frame::new().inner_margin(8).show(ui, |ui| {
            action = panel(
                ui,
                &sid,
                a,
                &mut model.worker_open,
                terminal,
                run,
                wide,
                needs_reply,
            );
        });
    };
    if large {
        egui::CentralPanel::default().show(root, &mut render);
    } else {
        egui::Panel::right("live-worker")
            .resizable(true)
            .default_size(370.0)
            .min_size(270.0)
            .max_size(space - 410.0)
            .show(root, &mut render);
    }
    (large, action)
}

fn matches_role(line: &str, role: &str) -> bool {
    if role.is_empty() || (role == "Lead" && line.starts_with("Plan ready · ")) {
        return true;
    }
    let mut fields = line.split(" · ");
    match fields.next() {
        Some("Started" | "Fallback" | "Retry") => fields.next() == Some(role),
        Some(name) => name == role,
        None => false,
    }
}

fn panel(
    ui: &mut Ui,
    sid: &str,
    a: &mut SquadActivity,
    open: &mut bool,
    terminal: &mut bool,
    run: Option<&str>,
    wide: bool,
    needs_reply: bool,
) -> Option<Action> {
    let mut action = None;
    ui.spacing_mut().button_padding = egui::vec2(6.0, 4.0);
    ui.spacing_mut().item_spacing = egui::vec2(4.0, 5.0);
    let mut hide = false;
    let live = a.started.is_some();
    ui.horizontal_wrapped(|ui| {
        hide = ui
            .button(if wide { "Hide" } else { "Back to chat" })
            .on_hover_text("Keep the worker running")
            .clicked();
        if wide
            && !needs_reply
            && ui
                .button(if a.expanded { "Dock" } else { "Expand" })
                .clicked()
        {
            a.expanded = !a.expanded;
        }
        if let Some(id) = run
            && ui.button("Stop worker").clicked()
        {
            action = Some(Action::SwarmCancel { run_id: id.into() });
        }
    });
    if hide {
        *open = false;
        a.expanded = false;
        a.resume_view();
        return action;
    }
    ui.horizontal_wrapped(|ui| {
        let name = match a.model_name.as_str() {
            "agy/gemini-pro-orchestrator-neon" => "Neon Orchestrator",
            _ => a.model_name.rsplit('/').next().unwrap_or_default(),
        };
        let name = name.chars().take(24).collect::<String>();
        ui.strong(if live {
            format!("Live · {name}")
        } else {
            "Run history".into()
        })
        .on_hover_text(&a.model_name);
        if let Some(last) = a.last_event
            && live
        {
            ui.weak(format!("Last event {}s ago", last.elapsed().as_secs()));
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs(1));
        } else if a.elapsed > 0 {
            ui.weak(format!("{}m {:02}s", a.elapsed / 60, a.elapsed % 60));
        }
    });

    ui.horizontal_wrapped(|ui| {
        let changed = ui
            .selectable_value(terminal, true, "Events")
            .on_hover_text("Read-only AGY event stream")
            .changed()
            | ui.selectable_value(terminal, false, "Activity").changed();
        if changed {
            a.jump = true;
        }
        if a.paused.is_some() {
            if ui.button("Resume").clicked() {
                a.resume_view();
            }
        } else if live
            && ui
                .button("Pause view")
                .on_hover_text("Freeze this view only. Work continues.")
                .clicked()
        {
            a.pause_view();
        }
        if ui.button("Latest").clicked() {
            a.resume_view();
        }
    });
    ui.horizontal_wrapped(|ui| {
        for role in ["", "Lead", "Implementer", "Goal", "Persist"] {
            if ui
                .selectable_value(
                    &mut a.filter,
                    role.to_owned(),
                    if role.is_empty() { "All" } else { role },
                )
                .changed()
            {
                a.jump = true;
            }
        }
    });
    if a.paused.is_some() {
        ui.label(format!("View paused · {} new updates", a.unseen));
    }
    let jump = std::mem::take(&mut a.jump);
    let history = a.visible();
    if live
        && a.model_name.starts_with("agy/")
        && a.stage == "Implementing"
        && ui
            .button("Open Terminal")
            .on_hover_text("Read-only events from this worker")
            .clicked()
        && let Err(e) = rchamber_app::swarm::open_agent_view()
    {
        ui.label(e);
    }
    let rows: Vec<_> = history
        .iter()
        .filter(|l| matches_role(l, &a.filter) && (*terminal || !l.contains(" · Tool #")))
        .collect();
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Copy log")
            .on_hover_text("Copy filtered history to the clipboard")
            .clicked()
        {
            ui.ctx().copy_text(
                rows.iter()
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join("\n"),
            );
        }
        ui.weak(format!("{} events", rows.len()));
        if a.dropped > 0 {
            ui.weak("Recent only")
                .on_hover_text("History keeps the last 300 events");
        }
    });
    ui.separator();
    let area = egui::ScrollArea::vertical()
        .id_salt(("worker-log", sid, &a.filter, *terminal))
        .auto_shrink([false, false])
        .stick_to_bottom(a.paused.is_none());

    let out = area.show(ui, |ui| {
        if rows.is_empty() {
            ui.weak("No events for this role yet.");
        }
        for (index, line) in rows.iter().enumerate() {
            let text = line
                .split_once(" · Text #")
                .and_then(|(_, v)| v.split_once(" · "))
                .map(|(_, text)| text);
            let value = text.unwrap_or(line);
            if *terminal {
                let short = value
                    .split_once(" · Tool #")
                    .and_then(|(_, step)| step.split_once(" · "))
                    .map(|(_, body)| body);
                if let Some(body) = short {
                    let (summary, details) = body.split_once('\n').unwrap_or((body, ""));
                    let rendered = if details.is_empty() {
                        summary.to_owned()
                    } else {
                        format!("{summary}  {details}")
                    };
                    ui.add(
                        egui::Label::new(egui::RichText::new(rendered).monospace().weak()).wrap(),
                    )
                    .on_hover_text(*line);
                } else {
                    ui.add(egui::Label::new(egui::RichText::new(value).monospace()).wrap());
                }
            } else {
                let (title, detail) = value.split_once('\n').unwrap_or((value, ""));
                if !detail.is_empty() || title.chars().count() > 120 {
                    ui.push_id((index, title.chars().take(32).collect::<String>()), |ui| {
                        ui.collapsing(title.chars().take(100).collect::<String>(), |ui| {
                            ui.label(value);
                        });
                    });
                } else {
                    ui.label(title);
                }
                ui.separator();
            }
            if a.repeats > 0
                && a.paused.is_none()
                && history.last().is_some_and(|last| std::ptr::eq(last, *line))
            {
                ui.weak(format!("Repeated {} times", a.repeats + 1));
            }
        }
        if jump {
            ui.scroll_to_cursor_animation(
                Some(egui::Align::BOTTOM),
                egui::style::ScrollAnimation::none(),
            );
        }
    });
    let distance = out.content_size.y - out.inner_rect.height() - out.state.clamped_offset().y;
    if !jump
        && live
        && a.paused.is_none()
        && distance > 4.0
        && ui.rect_contains_pointer(out.inner_rect)
        && ui.input(|i| i.smooth_scroll_delta.y > 0.0 || i.pointer.primary_down())
    {
        a.pause_view();
    }
    action
}
#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Pos2, Rect, Vec2};
    use rchamber_app::BackendEvent;
    fn send(model: &mut AppModel, message: String) {
        model.apply(BackendEvent::Activity {
            session_id: "qa".into(),
            message,
            auditing: None,
        });
    }
    fn start(model: &mut AppModel) {
        model.apply(BackendEvent::SwarmStarted {
            run_id: "run".into(),
            session_id: "qa".into(),
            objective: "Demo".into(),
        });
        send(
            model,
            "Started · Implementer · agy/gemini-pro-orchestrator-neon".into(),
        );
    }
    #[test]
    fn burst_keeps_one_step_even_across_usage_and_retry_boundaries() {
        let mut model = AppModel::default();
        start(&mut model);
        for i in 0..1000 {
            send(&mut model, format!("Implementer · Text #7 · updated {i}"));
            send(&mut model, "Implementer · Tool #8 · Active · read".into());
        }
        send(&mut model, "Implementer · Tool #8 · Done · read".into());
        send(&mut model, "Implementer · Usage · 12 tokens".into());
        send(&mut model, "Implementer · Response · updated 999".into());
        let a = &model.squad_activity["qa"];
        assert!(!model.worker_open);
        assert_eq!(a.history.len(), 5);
        assert_eq!(a.stage, "Implementing");
        assert_eq!(a.history[2], "Implementer · Text #7 · updated 999");
        assert_eq!(a.history[3], "Implementer · Tool #8 · Done · read");
        send(&mut model, "Retry · Implementer · test/b".into());
        send(&mut model, "Implementer · Text #7 · new attempt".into());
        assert_eq!(model.squad_activity["qa"].history.len(), 7);
        model.worker_open = true;
        start(&mut model);
        assert!(model.worker_open);
        assert_eq!(model.squad_activity["qa"].history.len(), 2);
    }
    // Read actual painted text locations, then inject pointer down/up across frames.
    fn label(shapes: &[egui::epaint::ClippedShape], target: &str) -> Option<Pos2> {
        shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == target => {
                Some(t.pos + t.galley.size() * 0.5)
            }
            _ => None,
        })
    }
    #[test]
    fn controls_survive_flood_and_hide_without_cancelling_worker() {
        for width in [390.0, 1100.0] {
            let ctx = egui::Context::default();
            let mut model = AppModel::default();
            let session = serde_json::from_value(
                serde_json::json!({"id":"qa","projectID":"p","time":{"created":1,"updated":2}}),
            )
            .unwrap();
            model.active = Some(rchamber_app::Chat::new(session));
            start(&mut model);
            let mut terminal = true;
            let mut frame = |model: &mut AppModel, events| {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 570.0))),
                    events,
                    ..Default::default()
                };
                let mut actions = vec![];
                let out = ctx.run_ui(input, |ui| {
                    let (full, action) = show(ui, model, &mut terminal, width);
                    assert!(action.is_none());
                    if !full {
                        egui::CentralPanel::default().show(ui, |ui| {
                            crate::composer::activity_strip(
                                ui,
                                model,
                                &crate::theme::Palette::light(),
                                "qa",
                                &mut actions,
                            );
                        });
                    }
                });
                assert!(actions.is_empty());
                let shapes = out.shapes.clone();
                out.drop_without_applying_deltas();
                shapes
            };
            let mut click = |model: &mut AppModel, target: &str| {
                frame(model, vec![]);
                let shapes = frame(model, vec![]);
                let pos =
                    label(&shapes, target).unwrap_or_else(|| panic!("missing {target} at {width}"));
                assert!(pos.x >= 0.0 && pos.x < width && pos.y >= 0.0 && pos.y < 570.0);
                frame(model, vec![Event::PointerMoved(pos)]);
                for pressed in [true, false] {
                    frame(
                        model,
                        vec![Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        }],
                    );
                }
            };
            click(&mut model, "View live");
            assert!(model.worker_open);
            click(&mut model, "Pause view");
            for n in 0..500 {
                send(&mut model, format!("Implementer · Tool #{n} · Done · read"));
            }
            let a = &model.squad_activity["qa"];
            assert_eq!(a.visible().len(), 2);
            assert_eq!(a.unseen, 500);
            assert_eq!(a.history.len(), 300);
            click(&mut model, "Latest");
            assert!(model.squad_activity["qa"].paused.is_none());
            click(&mut model, "Goal");
            assert_eq!(model.squad_activity["qa"].filter, "Goal");
            click(&mut model, "All");
            click(&mut model, "Activity");
            if width > 710.0 {
                click(&mut model, "Expand");
                assert!(model.squad_activity["qa"].expanded);
            }
            click(
                &mut model,
                if width > 710.0 {
                    "Hide"
                } else {
                    "Back to chat"
                },
            );
            assert!(!model.worker_open);
            assert_eq!(model.swarm_run.as_deref(), Some("run"));
            send(&mut model, "Implementer · Text #99 · still running".into());
            assert!(!model.worker_open);
            assert!(!terminal);
            model.worker_open = true;
            model.swarm_approval = Some(("run".into(), "Long plan".repeat(300)));
            model.squad_activity.get_mut("qa").unwrap().expanded = true;
            let out = ctx.run_ui(Default::default(), |ui| {
                let (full, action) = show(ui, &mut model, &mut terminal, width);
                assert!(
                    !full && action.is_none(),
                    "an approval must not be covered by a fullscreen log"
                );
            });
            out.drop_without_applying_deltas();
        }
    }
}
