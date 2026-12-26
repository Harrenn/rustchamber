//! Product tour: six RustChamber slides (Welcome, models, sessions, review,
//! machines, first project) rendered in a focus-trapped modal with painted
//! previews built from theme tokens, icons and the logo mark.

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{
    self, Align, Align2, CornerRadius, Id, Layout, Pos2, Rect, RichText, Sense, Stroke, StrokeKind,
    Ui, Vec2,
};
use rchamber_app::{AppModel, Connection};

use crate::app::RustChamber;
use crate::icons::{self, Icon};
use crate::logo;
use crate::motion;
use crate::overlay;
use crate::persist::{Settings, TOUR_VERSION};
use crate::theme::{self, Palette};
use crate::widgets;

pub const TOUR_MODAL_ID: &str = "tour/modal";

fn modal_id() -> Id {
    Id::unique(TOUR_MODAL_ID)
}

fn primary_id() -> Id {
    Id::unique("tour/primary")
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TourCaps {
    pub has_models: bool,
    pub has_free_models: bool,
    pub has_saved_servers: bool,
}

impl TourCaps {
    pub fn from_model(model: &AppModel) -> Self {
        let has_models = !model.models.is_empty() || !model.providers.is_empty();
        let has_free_models = model.models.iter().any(|model| {
            model.provider_id.eq_ignore_ascii_case("opencode")
                || model.provider_id.eq_ignore_ascii_case("zen")
                || model
                    .cost
                    .iter()
                    .any(|cost| cost.input == 0.0 && cost.output == 0.0)
        });
        let has_saved_servers = !model.connections.connections().is_empty();
        Self {
            has_models,
            has_free_models,
            has_saved_servers,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlideKind {
    Welcome,
    Models,
    Sessions,
    Review,
    Machines,
    Project,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slide {
    pub kind: SlideKind,
    pub title: &'static str,
    pub body: Vec<String>,
}

pub const SLIDE_TITLES: [&str; 6] = [
    "Welcome to RustChamber",
    "Choose your models",
    "Sessions, queue and context",
    "Review before you commit",
    "Work across machines",
    "Open your first project",
];

pub const BODY_WELCOME: &str =
    "Work with **one agent** or give a **team** of agents a goal. You choose the models they use.";
pub const BODY_MODELS_FREE: &str =
    "**OpenCode Zen** includes free open-weight models with usage limits.";
pub const BODY_MODELS_PROVIDERS: &str =
    "Connect a subscription or API key from one of **300+ providers**.";
pub const BODY_SESSIONS_1: &str = "In a **session**, ask an agent to change your project. Keep typing while it works: your message waits in the queue in order.";
pub const BODY_SESSIONS_2: &str = "The **Context** panel shows tokens, cost and what changed.";
pub const BODY_REVIEW: &str = "**Changes** stages or discards whole files, hunks or single lines. **Git** commits, syncs and browses history. **Files** edits with highlighting and native viewers.";
pub const BODY_MACHINES: &str = "Save **servers** and **SSH machines** in Settings → General. Each project remembers the server it lives on.";
pub const BODY_MACHINES_EMPTY: &str = "No saved servers yet — add one anytime";
pub const BODY_PROJECT: &str = "Choose an **existing project** or **clone** a repository. Then tell your agent what you want to change.";

pub fn slides(caps: &TourCaps) -> Vec<Slide> {
    let mut slides = Vec::with_capacity(6);
    slides.push(Slide {
        kind: SlideKind::Welcome,
        title: SLIDE_TITLES[0],
        body: vec![BODY_WELCOME.to_string()],
    });
    if caps.has_models {
        let mut body = Vec::new();
        if caps.has_free_models {
            body.push(BODY_MODELS_FREE.to_string());
        }
        body.push(BODY_MODELS_PROVIDERS.to_string());
        slides.push(Slide {
            kind: SlideKind::Models,
            title: SLIDE_TITLES[1],
            body,
        });
    }
    slides.push(Slide {
        kind: SlideKind::Sessions,
        title: SLIDE_TITLES[2],
        body: vec![BODY_SESSIONS_1.to_string(), BODY_SESSIONS_2.to_string()],
    });
    slides.push(Slide {
        kind: SlideKind::Review,
        title: SLIDE_TITLES[3],
        body: vec![BODY_REVIEW.to_string()],
    });
    let mut machines = vec![BODY_MACHINES.to_string()];
    if !caps.has_saved_servers {
        machines.push(BODY_MACHINES_EMPTY.to_string());
    }
    slides.push(Slide {
        kind: SlideKind::Machines,
        title: SLIDE_TITLES[4],
        body: machines,
    });
    slides.push(Slide {
        kind: SlideKind::Project,
        title: SLIDE_TITLES[5],
        body: vec![BODY_PROJECT.to_string()],
    });
    slides
}

/// One formatted run produced by the bold/placeholder parser.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
}

/// Replaces `{name}` placeholders and splits `**bold**` runs into spans.
pub fn parse_rich(input: &str, placeholders: &[(&str, &str)]) -> Vec<Span> {
    let mut substituted = input.to_string();
    for (key, value) in placeholders {
        substituted = substituted.replace(&format!("{{{key}}}"), value);
    }
    let mut spans = Vec::new();
    let mut rest = substituted.as_str();
    while let Some(start) = rest.find("**") {
        let before = &rest[..start];
        if !before.is_empty() {
            spans.push(Span {
                text: before.to_string(),
                bold: false,
            });
        }
        let after = &rest[start + 2..];
        if let Some(end) = after.find("**") {
            let bold = &after[..end];
            if !bold.is_empty() {
                spans.push(Span {
                    text: bold.to_string(),
                    bold: true,
                });
            }
            rest = &after[end + 2..];
        } else {
            if !after.is_empty() {
                spans.push(Span {
                    text: after.to_string(),
                    bold: false,
                });
            }
            rest = "";
        }
    }
    if !rest.is_empty() {
        spans.push(Span {
            text: rest.to_string(),
            bold: false,
        });
    }
    spans
}

pub fn step_label(index: usize, total: usize) -> String {
    format!(
        "Step {} of {}",
        index.min(total.saturating_sub(1)) + 1,
        total
    )
}

pub fn clamp_slide(index: usize, total: usize) -> usize {
    index.min(total.saturating_sub(1))
}

pub fn next_index(index: usize, total: usize) -> usize {
    if total == 0 {
        0
    } else {
        (index + 1).min(total - 1)
    }
}

pub fn prev_index(index: usize) -> usize {
    index.saturating_sub(1)
}

pub fn continue_label(last: bool) -> &'static str {
    if last { "Add project" } else { "Continue" }
}

/// Auto-show gating for the tour: once after onboarding completes, with no
/// projects, while the connection is Ready and Settings is closed.
pub fn should_show(
    settings: &Settings,
    has_projects: bool,
    ready: bool,
    show_settings: bool,
    workspace_override: bool,
) -> bool {
    settings.onboarding_done
        && settings.tour_seen_version != Some(TOUR_VERSION)
        && !has_projects
        && ready
        && !show_settings
        && !workspace_override
}

#[derive(Clone, Debug, Default)]
pub struct State {
    pub open: bool,
    pub index: usize,
    pub replay: bool,
    pub initialized: bool,
    pub entered_at: f64,
    pub slide_changed_at: f64,
    pub pending_focus: bool,
}

pub fn mark_seen(app: &mut RustChamber) {
    if app.settings.tour_seen_version != Some(TOUR_VERSION) {
        app.settings.tour_seen_version = Some(TOUR_VERSION);
        app.settings.save();
    }
}

pub fn open(app: &mut RustChamber, replay: bool) {
    app.ui.show_settings = false;
    let now = app.elapsed_seconds();
    let state = &mut app.ui.tour;
    state.open = true;
    state.index = 0;
    state.replay = replay;
    state.entered_at = now;
    state.slide_changed_at = now;
    state.pending_focus = true;
}

pub fn close(app: &mut RustChamber, ctx: &egui::Context, seen: bool) {
    if seen {
        mark_seen(app);
    }
    app.ui.tour.open = false;
    app.ui.tour.replay = false;
    overlay::restore_focus(ctx, modal_id());
}

pub fn skip(app: &mut RustChamber, ctx: &egui::Context) {
    close(app, ctx, true);
}

/// Syncs automatic gating and closes the tour when the first project appears.
pub fn frame(app: &mut RustChamber, ctx: &egui::Context) {
    app.ui.tour.initialized = true;
    let has_projects = !app.model.workspace_projects().is_empty();
    if app.ui.tour.open {
        if close_for_project(app.ui.tour.replay, has_projects) {
            close(app, ctx, true);
        }
        return;
    }
    let ready = matches!(app.model.connection, Connection::Ready);
    if should_show(
        &app.settings,
        has_projects,
        ready,
        app.ui.show_settings,
        crate::first_run::workspace_override(),
    ) {
        open(app, false);
    }
}

/// The first project appearing closes an automatic tour and marks it seen;
/// an explicit replay ignores the project count.
pub fn close_for_project(replay: bool, has_projects: bool) -> bool {
    !replay && has_projects
}

struct PreviewData {
    models: Vec<(String, String)>,
    servers: Vec<(String, bool)>,
}

fn preview_data(model: &AppModel) -> PreviewData {
    let models = model
        .models
        .iter()
        .take(3)
        .map(|model| (model.display_name().to_string(), model.provider_id.clone()))
        .collect::<Vec<_>>();
    let servers = model
        .connections
        .connections()
        .iter()
        .take(2)
        .map(|connection| (connection.display_name(), connection.is_ssh()))
        .collect::<Vec<_>>();
    PreviewData { models, servers }
}

enum TourAction {
    Skip,
    Finish,
    AddProvider,
    Advance,
}

pub fn show(ctx: &egui::Context, app: &mut RustChamber) {
    if !app.ui.tour.open {
        return;
    }
    let p = app.palette.clone();
    let caps = TourCaps::from_model(&app.model);
    let slide_list = slides(&caps);
    let total = slide_list.len();
    if total == 0 {
        close(app, ctx, true);
        return;
    }
    let mut state = std::mem::take(&mut app.ui.tour);
    state.index = clamp_slide(state.index, total);
    let now = app.elapsed_seconds();
    let duration = motion::duration_for(ctx, motion::NORMAL);
    let anim = if duration <= f32::EPSILON {
        1.0
    } else {
        (((now - state.slide_changed_at) as f32) / duration).clamp(0.0, 1.0)
    };
    if anim < 1.0 {
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }

    // Arrow keys change slides while the tour is open.
    if !app.ui.show_settings && !app.ui.palette_open && !app.ui.add_project.open {
        let (left, right) = ctx.input_mut(|input| {
            (
                input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft),
                input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight),
            )
        });
        if left && state.index > 0 {
            state.index = prev_index(state.index);
            state.slide_changed_at = now;
        } else if right && state.index + 1 < total {
            state.index = next_index(state.index, total);
            state.slide_changed_at = now;
        }
    }
    let slide = slide_list[state.index].clone();
    let data = preview_data(&app.model);
    let mut pending: Option<TourAction> = None;
    let screen = ctx.content_rect();
    let width = 860.0_f32.min((screen.width() - 32.0).max(260.0));
    let modal = overlay::Modal::new(modal_id(), "Product tour")
        .width(width)
        .escape(true)
        .backdrop(false)
        .initial_focus(Some(primary_id()))
        .show(ctx, |ui| {
            let content_width = ui.available_width();
            // Chrome: back arrow (hidden on slide 1) and Skip on the right.
            ui.horizontal(|ui| {
                if state.index > 0
                    && widgets::icon_button_hit(ui, Icon::ChevronLeft, 14.0, 28.0, p.fg_muted)
                        .on_hover_text("Back")
                        .clicked()
                {
                    state.index = prev_index(state.index);
                    state.slide_changed_at = now;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::ghost_button(ui, "Skip", None, &p).clicked() {
                        pending = Some(TourAction::Skip);
                    }
                });
            });
            ui.add_space(4.0);

            let narrow = content_width < 690.0;
            let mut text_column = |ui: &mut Ui| {
                ui.label(
                    RichText::new(slide.title)
                        .font(theme::font_semibold(18.0))
                        .color(p.fg),
                );
                ui.add_space(8.0);
                for paragraph in &slide.body {
                    let spans = parse_rich(paragraph, &[]);
                    let job = rich_job(&spans, content_width.min(460.0), &p);
                    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
                    let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
                    ui.painter().galley(rect.min, galley, p.fg);
                    ui.add_space(8.0);
                }
                if slide.kind == SlideKind::Models
                    && widgets::button(
                        ui,
                        "Add provider",
                        Some(Icon::Plus),
                        widgets::ButtonVariant::Outline,
                        widgets::ButtonSize::Md,
                        &p,
                    )
                    .clicked()
                {
                    pending = Some(TourAction::AddProvider);
                }
            };

            ui.scope(|ui| {
                ui.set_opacity(anim);
                let rise = if anim >= 1.0 {
                    0.0
                } else {
                    (1.0 - motion::Easing::EaseOut.apply(anim)) * 6.0
                };
                if narrow {
                    let preview_h = 150.0;
                    let (preview_rect, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), preview_h),
                        Sense::hover(),
                    );
                    paint_preview(
                        ui,
                        preview_rect.translate(Vec2::new(0.0, rise)),
                        &slide,
                        &p,
                        &data,
                    );
                    ui.add_space(12.0);
                    text_column(ui);
                } else {
                    ui.horizontal_top(|ui| {
                        let preview_w = 300.0;
                        let (preview_rect, _) =
                            ui.allocate_exact_size(Vec2::new(preview_w, 210.0), Sense::hover());
                        let preview_rect = preview_rect.translate(Vec2::new(0.0, rise));
                        paint_preview(ui, preview_rect, &slide, &p, &data);
                        ui.add_space(18.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new((content_width - preview_w - 18.0).max(200.0), 0.0),
                            Layout::top_down(Align::Min),
                            |ui| {
                                text_column(ui);
                            },
                        );
                    });
                }
            });
            ui.add_space(14.0);

            // Footer: dots, "Step n of N", primary Continue/Add project.
            ui.horizontal(|ui| {
                for (index, slide) in slide_list.iter().enumerate() {
                    let current = index == state.index;
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(24.0, 24.0), Sense::hover());
                    let response =
                        ui.interact(rect, Id::unique(("tour/dot", index)), Sense::click());
                    widgets::pointer(ui, &response);
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(egui::Role::Button, true, current, slide.title)
                    });
                    let hovered = response.hovered();
                    let color = if current {
                        p.primary
                    } else if hovered || response.has_focus() {
                        p.fg_muted
                    } else {
                        p.border_hover
                    };
                    ui.painter().circle_filled(
                        rect.center(),
                        if current { 5.0 } else { 4.0 },
                        color,
                    );
                    if response.has_focus() {
                        widgets::focus_ring(ui, rect.shrink(2.0), theme::radius::SM, &p);
                    }
                    if response.clicked() {
                        state.index = index;
                        state.slide_changed_at = now;
                    }
                }
                ui.add_space(6.0);
                let step = step_label(state.index, total);
                let step_response = ui.label(
                    RichText::new(&step)
                        .font(theme::font(theme::TEXT_META))
                        .color(p.fg_muted),
                );
                step_response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Status, true, step.clone())
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let last = state.index + 1 >= total;
                    let label = continue_label(last);
                    let response = ui.push_id(primary_id(), |ui| {
                        widgets::button(
                            ui,
                            label,
                            if last {
                                Some(Icon::FolderPlus)
                            } else {
                                Some(Icon::ChevronRight)
                            },
                            widgets::ButtonVariant::Primary,
                            widgets::ButtonSize::Md,
                            &p,
                        )
                    });
                    let response = response.inner;
                    if state.pending_focus {
                        response.request_focus();
                        state.pending_focus = false;
                    }
                    if response.clicked() {
                        pending = Some(if last {
                            TourAction::Finish
                        } else {
                            TourAction::Advance
                        });
                    }
                });
            });
        });

    app.ui.tour = state;
    if !modal.result.is_open() {
        skip(app, ctx);
        return;
    }
    if let Some(action) = pending {
        match action {
            TourAction::Skip => skip(app, ctx),
            TourAction::Finish => {
                close(app, ctx, true);
                app.open_add_project();
            }
            TourAction::Advance => {
                let caps = TourCaps::from_model(&app.model);
                let total = slides(&caps).len().max(1);
                app.ui.tour.index = next_index(app.ui.tour.index, total);
                app.ui.tour.slide_changed_at = app.elapsed_seconds();
            }
            TourAction::AddProvider => {
                close(app, ctx, true);
                crate::settings::open_providers(ctx);
                app.open_settings();
            }
        }
    }
}

fn rich_job(spans: &[Span], max_width: f32, p: &Palette) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = max_width.max(120.0);
    for span in spans {
        let (font, color) = if span.bold {
            (theme::font_semibold(14.0), p.fg)
        } else {
            (theme::font(14.0), p.fg_muted)
        };
        job.append(
            &span.text,
            0.0,
            TextFormat {
                font_id: font,
                color,
                ..Default::default()
            },
        );
    }
    job
}

fn paint_preview(ui: &Ui, rect: Rect, slide: &Slide, p: &Palette, data: &PreviewData) {
    let response = ui.interact(
        rect,
        Id::unique(("tour/preview", slide.title)),
        Sense::hover(),
    );
    let name = format!("Preview: {}", slide.title);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, name.clone()));
    let painter = ui.painter().with_clip_rect(rect.expand(2.0));
    let card = CornerRadius::same(theme::radius::XL);
    painter.rect_filled(rect, card, p.bg_soft);
    painter.rect_stroke(
        rect,
        card,
        Stroke::new(theme::HAIRLINE, p.border),
        StrokeKind::Inside,
    );
    let inner = rect.shrink(14.0);
    match slide.kind {
        SlideKind::Welcome => {
            let center = inner.center();
            for (offset, alpha) in [(0.42, 0.35), (0.30, 0.22), (0.18, 0.12)] {
                let radius = inner.width().min(inner.height()) * offset;
                painter.circle_stroke(center, radius, Stroke::new(1.5, p.fade(p.primary, alpha)));
            }
            logo::paint(
                &painter,
                Rect::from_center_size(center, Vec2::splat(64.0)),
                p.primary,
            );
        }
        SlideKind::Models => {
            let rows = if data.models.is_empty() {
                vec![
                    ("opencode/zen".to_string(), "opencode".to_string()),
                    ("fast-model".to_string(), "provider".to_string()),
                    ("reasoning-model".to_string(), "provider".to_string()),
                ]
            } else {
                data.models.clone()
            };
            let row_h = (inner.height() - 16.0).min(52.0) / rows.len().max(1) as f32;
            for (index, (model, provider)) in rows.iter().enumerate() {
                let row = Rect::from_min_size(
                    Pos2::new(inner.left(), inner.top() + index as f32 * (row_h + 8.0)),
                    Vec2::new(inner.width(), row_h),
                );
                painter.rect_filled(row, CornerRadius::same(theme::radius::MD), p.card);
                painter.rect_stroke(
                    row,
                    CornerRadius::same(theme::radius::MD),
                    Stroke::new(theme::HAIRLINE, p.border),
                    StrokeKind::Inside,
                );
                let badge = Rect::from_center_size(
                    Pos2::new(row.left() + 24.0, row.center().y),
                    Vec2::splat(22.0),
                );
                painter.rect_filled(badge, CornerRadius::same(theme::radius::SM), p.accent_soft);
                let initial = provider
                    .chars()
                    .next()
                    .map(|ch| ch.to_uppercase().to_string())
                    .unwrap_or_else(|| "M".into());
                painter.text(
                    badge.center(),
                    Align2::CENTER_CENTER,
                    initial,
                    theme::font_semibold(11.0),
                    p.primary_text,
                );
                painter.text(
                    Pos2::new(row.left() + 44.0, row.center().y),
                    Align2::LEFT_CENTER,
                    truncate_text(model, row.width() - 96.0, 11.0),
                    theme::font_medium(11.5),
                    p.fg,
                );
                let dot = Pos2::new(row.right() - 18.0, row.center().y);
                painter.circle_filled(dot, 3.5, p.primary);
            }
        }
        SlideKind::Sessions => {
            let bubble = Rect::from_min_size(
                Pos2::new(inner.left(), inner.top()),
                Vec2::new(inner.width() * 0.76, inner.height() * 0.36),
            );
            painter.rect_filled(bubble, CornerRadius::same(theme::radius::LG), p.user_bg);
            for line in 0..2 {
                let y = bubble.top() + 14.0 + line as f32 * 12.0;
                let w = (bubble.width() - 28.0) * if line == 0 { 0.84 } else { 0.56 };
                painter.rect_filled(
                    Rect::from_min_size(Pos2::new(bubble.left() + 14.0, y), Vec2::new(w, 5.0)),
                    CornerRadius::same(3),
                    p.fade(p.fg, 0.45),
                );
            }
            let chip = Rect::from_min_size(
                Pos2::new(inner.left(), bubble.bottom() + 10.0),
                Vec2::new(inner.width() * 0.58, 26.0),
            );
            painter.rect_filled(chip, CornerRadius::same(theme::radius::PILL), p.accent_soft);
            painter.text(
                Pos2::new(chip.left() + 11.0, chip.center().y),
                Align2::LEFT_CENTER,
                "Queued: next message",
                theme::font(10.5),
                p.primary_text,
            );
            let meter_label_y = chip.bottom() + 18.0;
            painter.text(
                Pos2::new(inner.left(), meter_label_y),
                Align2::LEFT_CENTER,
                "Context  ·  tokens  ·  cost",
                theme::font(10.0),
                p.fg_muted,
            );
            let bar = Rect::from_min_size(
                Pos2::new(inner.left(), meter_label_y + 10.0),
                Vec2::new(inner.width(), 7.0),
            );
            painter.rect_filled(bar, CornerRadius::same(4), p.card);
            painter.rect_filled(
                Rect::from_min_size(bar.min, Vec2::new(bar.width() * 0.42, bar.height())),
                CornerRadius::same(4),
                p.primary,
            );
        }
        SlideKind::Review => {
            let rail_w = 38.0;
            let rail = Rect::from_min_size(inner.min, Vec2::new(rail_w, inner.height()));
            painter.rect_filled(rail, CornerRadius::same(theme::radius::MD), p.card);
            for (index, icon) in [Icon::Diff, Icon::Branch, Icon::File, Icon::Terminal]
                .into_iter()
                .enumerate()
            {
                let icon_rect = Rect::from_center_size(
                    Pos2::new(rail.center().x, rail.top() + 22.0 + index as f32 * 30.0),
                    Vec2::splat(14.0),
                );
                if icon_rect.bottom() > rail.bottom() {
                    break;
                }
                icons::paint(
                    ui,
                    icon,
                    icon_rect,
                    if index == 0 {
                        p.primary_text
                    } else {
                        p.fg_muted
                    },
                );
            }
            let diff_left = rail.right() + 10.0;
            let row_h = ((inner.height() - 4.0) / 6.0).max(12.0);
            let kinds = [1, 1, 0, 2, 2, 0];
            for (index, kind) in kinds.into_iter().enumerate() {
                let row = Rect::from_min_size(
                    Pos2::new(diff_left, inner.top() + index as f32 * row_h),
                    Vec2::new(inner.right() - diff_left, row_h - 3.0),
                );
                let (bg, sign, sign_color) = match kind {
                    1 => (p.diff_added_bg, "+", p.diff_added),
                    2 => (p.diff_removed_bg, "-", p.diff_removed),
                    _ => (p.card, " ", p.fg_muted),
                };
                painter.rect_filled(row, CornerRadius::same(3), bg);
                painter.text(
                    Pos2::new(row.left() + 6.0, row.center().y),
                    Align2::LEFT_CENTER,
                    sign,
                    theme::font_mono(10.0),
                    sign_color,
                );
                let width = (row.width() - 26.0) * (0.55 + 0.07 * (index as f32));
                painter.rect_filled(
                    Rect::from_min_size(
                        Pos2::new(row.left() + 18.0, row.center().y - 2.0),
                        Vec2::new(width.max(8.0), 4.0),
                    ),
                    CornerRadius::same(2),
                    p.fade(p.fg, 0.28),
                );
            }
        }
        SlideKind::Machines => {
            let mut rows: Vec<(String, bool)> = vec![("Local".to_string(), false)];
            rows.extend(data.servers.iter().cloned());
            if data.servers.is_empty() {
                rows.push(("No saved servers yet".to_string(), true));
            }
            for (index, (name, ssh)) in rows.iter().take(3).enumerate() {
                let row = Rect::from_min_size(
                    Pos2::new(inner.left(), inner.top() + index as f32 * 42.0),
                    Vec2::new(inner.width(), 34.0),
                );
                if row.bottom() > inner.bottom() + 4.0 {
                    break;
                }
                painter.rect_filled(row, CornerRadius::same(theme::radius::MD), p.card);
                painter.rect_stroke(
                    row,
                    CornerRadius::same(theme::radius::MD),
                    Stroke::new(theme::HAIRLINE, p.border),
                    StrokeKind::Inside,
                );
                let icon = if index == 0 { Icon::Home } else { Icon::Server };
                icons::paint(
                    ui,
                    icon,
                    Rect::from_center_size(
                        Pos2::new(row.left() + 18.0, row.center().y),
                        Vec2::splat(14.0),
                    ),
                    p.fg_muted,
                );
                painter.text(
                    Pos2::new(row.left() + 34.0, row.center().y),
                    Align2::LEFT_CENTER,
                    truncate_text(name, row.width() - 96.0, 11.0),
                    theme::font_medium(11.5),
                    p.fg,
                );
                let chip_label = if index == 0 {
                    "Local"
                } else if *ssh {
                    "SSH"
                } else {
                    "Server"
                };
                let chip = Rect::from_center_size(
                    Pos2::new(row.right() - 30.0, row.center().y),
                    Vec2::new(42.0, 18.0),
                );
                painter.rect_filled(chip, CornerRadius::same(theme::radius::XS), p.tag_bg);
                painter.text(
                    chip.center(),
                    Align2::CENTER_CENTER,
                    chip_label,
                    theme::font_mono(9.5),
                    p.fg_muted,
                );
            }
        }
        SlideKind::Project => {
            let rows = [
                (Icon::FolderOpen, "Add project folder…", "OPEN"),
                (Icon::Download, "Clone repository…", "GIT"),
                (Icon::FolderInput, "Pick a local folder", "PATH"),
            ];
            for (index, (icon, label, hint)) in rows.into_iter().enumerate() {
                let row = Rect::from_min_size(
                    Pos2::new(inner.left(), inner.top() + index as f32 * 42.0),
                    Vec2::new(inner.width(), 34.0),
                );
                painter.rect_filled(row, CornerRadius::same(theme::radius::MD), p.card);
                painter.rect_stroke(
                    row,
                    CornerRadius::same(theme::radius::MD),
                    Stroke::new(theme::HAIRLINE, p.border),
                    StrokeKind::Inside,
                );
                icons::paint(
                    ui,
                    icon,
                    Rect::from_center_size(
                        Pos2::new(row.left() + 18.0, row.center().y),
                        Vec2::splat(14.0),
                    ),
                    p.primary_text,
                );
                painter.text(
                    Pos2::new(row.left() + 34.0, row.center().y),
                    Align2::LEFT_CENTER,
                    label,
                    theme::font_medium(11.5),
                    p.fg,
                );
                let tag = Rect::from_center_size(
                    Pos2::new(row.right() - 30.0, row.center().y),
                    Vec2::new(42.0, 18.0),
                );
                painter.rect_filled(tag, CornerRadius::same(theme::radius::XS), p.tag_bg);
                painter.text(
                    tag.center(),
                    Align2::CENTER_CENTER,
                    hint,
                    theme::font_mono(9.5),
                    p.fg_muted,
                );
            }
        }
    }
}

fn truncate_text(text: &str, max_width: f32, size: f32) -> String {
    if max_width <= 12.0 {
        return String::new();
    }
    if (text.chars().count() as f32) * size * 0.55 <= max_width {
        return text.to_string();
    }
    let max_chars = (max_width / (size * 0.55)).floor().max(1.0) as usize;
    let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parser_handles_bold_and_placeholders() {
        let spans = parse_rich("Hello **bold** and {name}.", &[("name", "world")]);
        assert_eq!(
            spans,
            vec![
                Span {
                    text: "Hello ".into(),
                    bold: false
                },
                Span {
                    text: "bold".into(),
                    bold: true
                },
                Span {
                    text: " and world.".into(),
                    bold: false
                },
            ]
        );
        let model = parse_rich(
            "RustChamber targets 2.x on OpenCode {version}.",
            &[("version", "2.1.0")],
        );
        assert_eq!(model.len(), 1);
        assert_eq!(model[0].text, "RustChamber targets 2.x on OpenCode 2.1.0.");
    }

    #[test]
    fn capability_flags_hide_models_and_adapt_machines() {
        let empty = slides(&TourCaps::default());
        assert_eq!(empty.len(), 5);
        assert!(empty.iter().all(|slide| slide.kind != SlideKind::Models));
        assert!(
            empty
                .iter()
                .find(|slide| slide.kind == SlideKind::Machines)
                .unwrap()
                .body
                .iter()
                .any(|line| line == BODY_MACHINES_EMPTY)
        );

        let full = slides(&TourCaps {
            has_models: true,
            has_free_models: true,
            has_saved_servers: true,
        });
        assert_eq!(full.len(), 6);
        let models = full
            .iter()
            .find(|slide| slide.kind == SlideKind::Models)
            .unwrap();
        assert!(models.body.iter().any(|line| line == BODY_MODELS_FREE));
        assert!(models.body.iter().any(|line| line == BODY_MODELS_PROVIDERS));
        let machines = full
            .iter()
            .find(|slide| slide.kind == SlideKind::Machines)
            .unwrap();
        assert!(!machines.body.iter().any(|line| line == BODY_MACHINES_EMPTY));

        let paid = slides(&TourCaps {
            has_models: true,
            has_free_models: false,
            has_saved_servers: false,
        });
        let models = paid
            .iter()
            .find(|slide| slide.kind == SlideKind::Models)
            .unwrap();
        assert!(!models.body.iter().any(|line| line == BODY_MODELS_FREE));
        assert_eq!(paid.len(), 6);
    }

    #[test]
    fn slide_order_titles_and_bodies_match_the_spec() {
        let all = slides(&TourCaps {
            has_models: true,
            has_free_models: true,
            has_saved_servers: true,
        });
        let titles: Vec<&str> = all.iter().map(|slide| slide.title).collect();
        assert_eq!(titles, SLIDE_TITLES.to_vec());
        assert_eq!(all[0].body, vec![BODY_WELCOME.to_string()]);
        assert_eq!(
            all[2].body,
            vec![BODY_SESSIONS_1.to_string(), BODY_SESSIONS_2.to_string()]
        );
        assert_eq!(all[3].body, vec![BODY_REVIEW.to_string()]);
        assert_eq!(all[5].body, vec![BODY_PROJECT.to_string()]);
    }

    #[test]
    fn navigation_helpers_clamp_and_label() {
        assert_eq!(clamp_slide(10, 6), 5);
        assert_eq!(next_index(0, 6), 1);
        assert_eq!(next_index(5, 6), 5);
        assert_eq!(prev_index(0), 0);
        assert_eq!(prev_index(3), 2);
        assert_eq!(step_label(0, 6), "Step 1 of 6");
        assert_eq!(step_label(5, 6), "Step 6 of 6");
        assert_eq!(continue_label(false), "Continue");
        assert_eq!(continue_label(true), "Add project");
        assert!(close_for_project(false, true));
        assert!(!close_for_project(false, false));
        assert!(!close_for_project(true, true));
    }

    #[test]
    fn tour_gate_requires_done_ready_and_unseen() {
        let mut settings = Settings::default();
        assert!(!should_show(&settings, false, true, false, false));
        settings.onboarding_done = true;
        assert!(should_show(&settings, false, true, false, false));
        assert!(!should_show(&settings, true, true, false, false));
        assert!(!should_show(&settings, false, false, false, false));
        assert!(!should_show(&settings, false, true, true, false));
        assert!(!should_show(&settings, false, true, false, true));
        settings.tour_seen_version = Some(TOUR_VERSION);
        assert!(!should_show(&settings, false, true, false, false));
        // A newer tour version becomes eligible again.
        settings.tour_seen_version = Some(TOUR_VERSION - 1);
        assert!(should_show(&settings, false, true, false, false));
    }
}
