pub mod accounts;
pub mod icons;
pub mod instances;
pub mod mods_view;
pub mod runtimes;
pub mod settings;
pub mod sidebar;
pub mod skin_viewer;
pub mod updates;

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Margin, Stroke, Visuals};
use std::sync::Arc;

// Eye-friendly Oxide Slate Dark palette with Oxidized Copper + Patina accents
pub const BG: Color32 = Color32::from_rgb(22, 25, 29); // #16191D
#[allow(dead_code)]
pub const SIDEBAR_BG: Color32 = Color32::from_rgb(18, 21, 25); // #121519
pub const CARD: Color32 = Color32::from_rgb(29, 33, 39); // #1D2127
pub const MUTED: Color32 = Color32::from_rgb(37, 42, 50); // #252A32
pub const HOVER: Color32 = Color32::from_rgb(46, 52, 62); // #2E343E
pub const BORDER: Color32 = Color32::from_rgb(48, 55, 66); // #303742
pub const BORDER_HOVER: Color32 = Color32::from_rgb(70, 80, 95); // #46505F
pub const FG: Color32 = Color32::from_rgb(230, 235, 241); // #E6EBF1
pub const BODY_FG: Color32 = Color32::from_rgb(198, 206, 218); // #C6CEDA
pub const MUTED_FG: Color32 = Color32::from_rgb(148, 160, 176); // #94A0B0
pub const PRIMARY_BG: Color32 = Color32::from_rgb(212, 119, 68); // #D47744 (Oxide Copper)
pub const PRIMARY_FG: Color32 = Color32::from_rgb(20, 17, 15); // #14110F
pub const OXIDE_ACCENT: Color32 = Color32::from_rgb(78, 200, 184); // #4EC8B8 (Verdigris Patina)
pub const DESTRUCTIVE: Color32 = Color32::from_rgb(248, 113, 113); // #F87171
pub const DESTRUCTIVE_BG: Color32 = Color32::from_rgb(59, 34, 38); // #3B2226
pub const SUCCESS: Color32 = Color32::from_rgb(52, 211, 153); // #34D399
pub const WIN_ACCENT: Color32 = OXIDE_ACCENT;

pub fn apply_theme(ctx: &egui::Context) {
    load_native_fonts(ctx);

    let mut visuals = Visuals::dark();
    visuals.window_fill = BG;
    visuals.panel_fill = BG;
    visuals.faint_bg_color = MUTED;
    visuals.extreme_bg_color = Color32::from_rgb(26, 30, 36);

    visuals.widgets.noninteractive.bg_fill = CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, FG);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    visuals.widgets.inactive.bg_fill = MUTED;
    visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, FG);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::NONE;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, FG);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.bg_fill = HOVER;
    visuals.widgets.active.bg_stroke = Stroke::NONE;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, FG);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(78, 200, 184, 55);
    visuals.selection.stroke = Stroke::new(1.0_f32, OXIDE_ACCENT);
    visuals.hyperlink_color = OXIDE_ACCENT;
    visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.window_corner_radius = CornerRadius::same(8);
    visuals.popup_shadow = egui::epaint::Shadow::NONE;
    visuals.window_shadow = egui::epaint::Shadow::NONE;

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.interact_size.y = 30.0;
    style.spacing.window_margin = Margin::same(16);
    style.animation_time = 0.14;
    ctx.set_style(style);
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgba_premultiplied(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
        (a.a() as f32 + (b.a() as f32 - a.a() as f32) * t) as u8,
    )
}

pub fn modal_backdrop_and_offset(ctx: &egui::Context, id: &str, open: bool) -> (f32, f32) {
    let anim_id = egui::Id::new(("modal_anim", id));
    if !open {
        ctx.animate_value_with_time(anim_id, 0.0, 0.0);
        return (0.0, 0.0);
    }
    let raw = ctx.animate_value_with_time(anim_id, 1.0, 0.16);
    let t = 1.0 - (1.0 - raw).powi(3);

    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new(("scrim", id)))
        .fixed_pos(screen.min)
        .order(egui::Order::Middle)
        .interactable(true)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter()
                .rect_filled(rect, 0.0, Color32::from_black_alpha((145.0 * t) as u8));
        });

    (t, (1.0 - t) * 10.0)
}

fn load_native_fonts(ctx: &egui::Context) {
    #[cfg(target_os = "windows")]
    {
        if let Ok(segoe_bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
            let mut fonts = FontDefinitions::empty();
            fonts.font_data.insert(
                "segoe_ui".into(),
                Arc::new(FontData::from_owned(segoe_bytes)),
            );
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .push("segoe_ui".into());

            if let Ok(consola_bytes) = std::fs::read(r"C:\Windows\Fonts\consola.ttf") {
                fonts.font_data.insert(
                    "consolas".into(),
                    Arc::new(FontData::from_owned(consola_bytes)),
                );
                fonts
                    .families
                    .entry(FontFamily::Monospace)
                    .or_default()
                    .push("consolas".into());
            } else {
                fonts
                    .families
                    .entry(FontFamily::Monospace)
                    .or_default()
                    .push("segoe_ui".into());
            }

            if let Ok(sym_bytes) = std::fs::read(r"C:\Windows\Fonts\seguisym.ttf") {
                fonts.font_data.insert(
                    "segoe_ui_symbol".into(),
                    Arc::new(FontData::from_owned(sym_bytes)),
                );
                fonts
                    .families
                    .entry(FontFamily::Proportional)
                    .or_default()
                    .push("segoe_ui_symbol".into());
                fonts
                    .families
                    .entry(FontFamily::Monospace)
                    .or_default()
                    .push("segoe_ui_symbol".into());
            }

            egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
            ctx.set_fonts(fonts);
            return;
        }
    }

    let mut fonts = FontDefinitions::default();
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    ctx.set_fonts(fonts);
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(24, 28, 34, 215))
        .corner_radius(8)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .inner_margin(Margin::same(14))
}

pub fn primary_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(egui::RichText::new(text).color(PRIMARY_FG).strong().size(13.0))
        .fill(PRIMARY_BG)
        .stroke(Stroke::NONE)
        .corner_radius(6)
}

pub fn secondary_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(egui::RichText::new(text).color(FG).size(13.0))
        .fill(HOVER)
        .stroke(Stroke::NONE)
        .corner_radius(6)
}

pub fn outline_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(egui::RichText::new(text).color(FG).size(13.0))
        .fill(MUTED)
        .stroke(Stroke::NONE)
        .corner_radius(6)
}

pub fn destructive_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(egui::RichText::new(text).color(DESTRUCTIVE).size(13.0))
        .fill(DESTRUCTIVE_BG)
        .stroke(Stroke::NONE)
        .corner_radius(6)
}

pub fn icon_button(
    ui: &mut egui::Ui,
    icon: crate::ui::icons::UiIcon,
    tooltip: &str,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::click());
    let fill = if resp.hovered() { HOVER } else { MUTED };
    let p = ui.painter();
    p.rect_filled(rect, 6.0, fill);
    let icon_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(15.0, 15.0));
    crate::ui::icons::paint_ui_icon(p, icon_rect, icon, FG);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tooltip)
}

pub fn destructive_icon_button(
    ui: &mut egui::Ui,
    icon: crate::ui::icons::UiIcon,
    tooltip: &str,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::click());
    let fill = if resp.hovered() {
        Color32::from_rgb(78, 41, 47)
    } else {
        DESTRUCTIVE_BG
    };
    let p = ui.painter();
    p.rect_filled(rect, 6.0, fill);
    let icon_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(15.0, 15.0));
    crate::ui::icons::paint_ui_icon(p, icon_rect, icon, DESTRUCTIVE);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tooltip)
}

pub fn primary_icon_button(
    ui: &mut egui::Ui,
    icon: crate::ui::icons::UiIcon,
    label: &str,
) -> egui::Response {
    let font = egui::FontId::proportional(13.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, PRIMARY_FG);
    let w = (galley.size().x + 42.0).max(80.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 30.0), egui::Sense::click());
    let fill = if resp.hovered() {
        Color32::from_rgb(224, 132, 82)
    } else {
        PRIMARY_BG
    };
    let p = ui.painter();
    p.rect_filled(rect, 6.0, fill);
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.min.x + 17.0, rect.center().y),
        egui::vec2(14.0, 14.0),
    );
    crate::ui::icons::paint_ui_icon(p, icon_rect, icon, PRIMARY_FG);
    p.galley(
        egui::pos2(rect.min.x + 29.0, rect.center().y - galley.size().y * 0.5),
        galley,
        PRIMARY_FG,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn destructive_label_icon_button(
    ui: &mut egui::Ui,
    icon: crate::ui::icons::UiIcon,
    label: &str,
) -> egui::Response {
    let font = egui::FontId::proportional(13.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, DESTRUCTIVE);
    let w = (galley.size().x + 42.0).max(80.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 30.0), egui::Sense::click());
    let fill = if resp.hovered() {
        Color32::from_rgb(78, 41, 47)
    } else {
        DESTRUCTIVE_BG
    };
    let p = ui.painter();
    p.rect_filled(rect, 6.0, fill);
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.min.x + 17.0, rect.center().y),
        egui::vec2(14.0, 14.0),
    );
    crate::ui::icons::paint_ui_icon(p, icon_rect, icon, DESTRUCTIVE);
    p.galley(
        egui::pos2(rect.min.x + 29.0, rect.center().y - galley.size().y * 0.5),
        galley,
        DESTRUCTIVE,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn loading_primary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let font = egui::FontId::proportional(13.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, PRIMARY_FG);
    let w = (galley.size().x + 42.0).max(96.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 30.0), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 6.0, Color32::from_rgb(176, 102, 62));

    let time = ui.input(|i| i.time) as f32;
    let center = egui::pos2(rect.min.x + 17.0, rect.center().y);
    let radius = 5.5_f32;
    let start_angle = time * 5.0;
    let sweep = std::f32::consts::TAU * 0.7;
    let segments = 16usize;
    let pts: Vec<egui::Pos2> = (0..=segments)
        .map(|s| {
            let a = start_angle + sweep * (s as f32 / segments as f32);
            egui::pos2(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect();
    p.add(egui::Shape::line(pts, Stroke::new(1.8_f32, PRIMARY_FG)));
    ui.ctx().request_repaint();

    p.galley(
        egui::pos2(rect.min.x + 29.0, rect.center().y - galley.size().y * 0.5),
        galley,
        PRIMARY_FG,
    );
    resp
}

pub fn update_icon_button(ui: &mut egui::Ui, tooltip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::click());
    let fill = if resp.hovered() {
        Color32::from_rgb(95, 214, 198)
    } else {
        OXIDE_ACCENT
    };
    let p = ui.painter();
    p.rect_filled(rect, 6.0, fill);
    let icon_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(16.0, 16.0));
    crate::ui::icons::paint_ui_icon(p, icon_rect, crate::ui::icons::UiIcon::Update, PRIMARY_FG);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tooltip)
}

pub fn accent_icon_button(
    ui: &mut egui::Ui,
    icon: crate::ui::icons::UiIcon,
    label: &str,
) -> egui::Response {
    let font = egui::FontId::proportional(13.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, PRIMARY_FG);
    let w = (galley.size().x + 42.0).max(88.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 30.0), egui::Sense::click());
    let fill = if resp.hovered() {
        Color32::from_rgb(95, 214, 198)
    } else {
        OXIDE_ACCENT
    };
    let p = ui.painter();
    p.rect_filled(rect, 6.0, fill);
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.min.x + 17.0, rect.center().y),
        egui::vec2(15.0, 15.0),
    );
    crate::ui::icons::paint_ui_icon(p, icon_rect, icon, PRIMARY_FG);
    p.galley(
        egui::pos2(rect.min.x + 29.0, rect.center().y - galley.size().y * 0.5),
        galley,
        PRIMARY_FG,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn installed_icon_badge(ui: &mut egui::Ui, tooltip: &str) {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 6.0, Color32::from_rgb(30, 54, 46));
    let icon_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(15.0, 15.0));
    crate::ui::icons::paint_ui_icon(p, icon_rect, crate::ui::icons::UiIcon::Check, SUCCESS);
    resp.on_hover_text(tooltip);
}

pub fn installed_pill(ui: &mut egui::Ui, label: &str) {
    let font = egui::FontId::proportional(13.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, SUCCESS);
    let w = (galley.size().x + 42.0).max(88.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 30.0), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 6.0, Color32::from_rgb(30, 54, 46));
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.min.x + 17.0, rect.center().y),
        egui::vec2(15.0, 15.0),
    );
    crate::ui::icons::paint_ui_icon(p, icon_rect, crate::ui::icons::UiIcon::Check, SUCCESS);
    p.galley(
        egui::pos2(rect.min.x + 29.0, rect.center().y - galley.size().y * 0.5),
        galley,
        SUCCESS,
    );
}

pub fn badge(ui: &mut egui::Ui, text: &str) {
    let font = egui::FontId::proportional(11.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font, MUTED_FG);
    let size = egui::vec2(galley.size().x + 14.0, 20.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 4.0, MUTED);
    p.rect_stroke(
        rect,
        4.0,
        Stroke::new(1.0_f32, BORDER),
        egui::StrokeKind::Inside,
    );
    let text_pos = egui::pos2(
        rect.min.x + 7.0,
        rect.center().y - galley.size().y * 0.5,
    );
    p.galley(text_pos, galley, MUTED_FG);
}

pub fn status_badge(ui: &mut egui::Ui, text: &str, dot_color: Color32) {
    let font = egui::FontId::proportional(11.0);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, FG);
    let size = egui::vec2(galley.size().x + 24.0, 20.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 4.0, MUTED);
    p.rect_stroke(
        rect,
        4.0,
        Stroke::new(1.0_f32, BORDER),
        egui::StrokeKind::Inside,
    );
    p.circle_filled(egui::pos2(rect.min.x + 10.0, rect.center().y), 3.0, dot_color);
    let text_pos = egui::pos2(
        rect.min.x + 17.0,
        rect.center().y - galley.size().y * 0.5,
    );
    p.galley(text_pos, galley, FG);
}

pub fn segmented_tabs<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    current: &mut T,
    items: &[(T, &str)],
) -> bool {
    let mut changed = false;
    let first_label = items.first().map(|(_, l)| *l).unwrap_or("");
    let last_label = items.last().map(|(_, l)| *l).unwrap_or("");
    let tab_group_id = ui
        .id()
        .with(("seg_tab_group", items.len(), first_label, last_label));
    egui::Frame::new()
        .fill(MUTED)
        .corner_radius(6)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (idx, (val, label)) in items.iter().enumerate() {
                    let active = *current == *val;
                    let t = ui.ctx().animate_bool_with_time(
                        tab_group_id.with((idx, *label)),
                        active,
                        0.14,
                    );
                    let fill = lerp_color(Color32::TRANSPARENT, CARD, t);
                    let color = lerp_color(MUTED_FG, FG, t);
                    let btn = egui::Button::new(egui::RichText::new(*label).color(color).size(12.5))
                        .fill(fill)
                        .stroke(Stroke::NONE)
                        .corner_radius(4);
                    if ui.add(btn).clicked() && !active {
                        *current = *val;
                        changed = true;
                    }
                }
            });
        });
    changed
}

pub fn draw_confirm_modal(app: &mut crate::app::OxideApp, ctx: &egui::Context) {
    let (t, y_offset) = modal_backdrop_and_offset(ctx, "confirm_action", app.confirm_action.is_some());
    let Some(action) = app.confirm_action.clone() else {
        return;
    };

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.confirm_action = None;
        return;
    }

    let (title, body, confirm_label) = match &action {
        crate::app::ConfirmAction::DeleteInstance {
            name, mc_version, ..
        } => (
            "Delete Instance",
            format!(
                "Delete \"{}\" ({})? This will permanently remove its saves, mods, configs, natives, and any unused Minecraft {} / loader files.",
                name, mc_version, mc_version
            ),
            "Delete",
        ),
        crate::app::ConfirmAction::RemoveAccount { username, .. } => (
            "Remove Account",
            format!("Remove account \"{}\" from Oxide Launcher?", username),
            "Remove",
        ),
        crate::app::ConfirmAction::RemoveMod { mod_item, .. } => (
            "Remove Mod",
            format!(
                "Delete \"{}\" ({}) from this instance?",
                mod_item.name, mod_item.filename
            ),
            "Remove",
        ),
        crate::app::ConfirmAction::DeleteRuntime { label, .. } => (
            "Delete Java Runtime",
            format!("Delete managed runtime \"{}\" from disk?", label),
            "Delete",
        ),
    };

    let mut open = true;
    let mut confirmed = false;
    egui::Window::new(title)
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, y_offset))
        .order(egui::Order::Foreground)
        .default_width(360.0)
        .show(ctx, |ui| {
            ui.multiply_opacity(t);
            ui.label(egui::RichText::new(body).size(13.0).color(FG));
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(destructive_button(confirm_label)).clicked() {
                        confirmed = true;
                    }
                    if ui.add(outline_button("Cancel")).clicked() {
                        app.confirm_action = None;
                    }
                });
            });
        });

    if confirmed {
        app.execute_confirm_action();
    } else if !open {
        app.confirm_action = None;
    }
}

/// Windows 11-style 4px rounded progress bar (determinate or animated indeterminate pulse).
pub fn win11_progress_bar(ui: &mut egui::Ui, progress: Option<f32>, width: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 4.0), egui::Sense::hover());
    let p = ui.painter();
    let track_col = BORDER;
    p.rect_filled(rect, 2.0, track_col);

    match progress {
        Some(frac) => {
            let f = frac.clamp(0.0, 1.0);
            if f > 0.005 {
                let fill_rect = egui::Rect::from_min_size(
                    rect.min,
                    egui::vec2((rect.width() * f).max(4.0), rect.height()),
                );
                p.rect_filled(fill_rect, 2.0, WIN_ACCENT);
            }
        }
        None => {
            ui.ctx().request_repaint();
            let t = (ui.ctx().input(|i| i.time) * 0.85) as f32;
            let phase = t.fract();
            let bar_w = rect.width() * 0.34;
            let x0 = rect.min.x + (rect.width() + bar_w) * phase - bar_w;
            let clamped_x0 = x0.max(rect.min.x);
            let clamped_x1 = (x0 + bar_w).min(rect.max.x);
            if clamped_x1 > clamped_x0 {
                let fill_rect = egui::Rect::from_min_max(
                    egui::pos2(clamped_x0, rect.min.y),
                    egui::pos2(clamped_x1, rect.max.y),
                );
                p.rect_filled(fill_rect, 2.0, WIN_ACCENT);
            }
        }
    }
}

/// Animated pill toggle switch matching Zinc Dark + Windows 11 accent.
pub fn toggle_switch(ui: &mut egui::Ui, value: &mut bool) -> egui::Response {
    let size = egui::vec2(38.0, 20.0);
    let (rect, mut resp) = ui.allocate_exact_size(size, egui::Sense::click());
    if resp.clicked() {
        *value = !*value;
        resp.mark_changed();
    }

    let t = ui
        .ctx()
        .animate_bool_with_time(resp.id, *value, 0.14);
    let track_off = if resp.hovered() {
        HOVER
    } else {
        MUTED
    };
    let track_col = lerp_color(track_off, WIN_ACCENT, t);
    let stroke_col = lerp_color(BORDER_HOVER, WIN_ACCENT, t);
    let thumb_col = lerp_color(MUTED_FG, BG, t);

    let p = ui.painter();
    p.rect_filled(rect, 10.0, track_col);
    p.rect_stroke(
        rect,
        10.0,
        Stroke::new(1.0_f32, stroke_col),
        egui::StrokeKind::Inside,
    );
    let thumb_x = egui::lerp((rect.min.x + 10.0)..=(rect.max.x - 10.0), t);
    p.circle_filled(egui::pos2(thumb_x, rect.center().y), 6.5, thumb_col);

    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn sleek_slider_raw(
    ui: &mut egui::Ui,
    id_salt: &str,
    frac: &mut f32,
    width: f32,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(width, 22.0),
        egui::Sense::click_and_drag(),
    );
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let pad = 8.0;
    let track_x0 = rect.min.x + pad;
    let track_x1 = (rect.max.x - pad).max(track_x0 + 1.0);
    let track_w = track_x1 - track_x0;

    let mut changed = false;
    if (resp.dragged() || resp.clicked())
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let new_f = ((pos.x - track_x0) / track_w).clamp(0.0, 1.0);
        if (new_f - *frac).abs() > 1e-5 {
            *frac = new_f;
            changed = true;
        }
    }

    let cy = rect.center().y;
    let thumb_x = track_x0 + track_w * (*frac).clamp(0.0, 1.0);
    let p = ui.painter();

    p.rect_filled(
        egui::Rect::from_min_max(egui::pos2(track_x0, cy - 2.0), egui::pos2(track_x1, cy + 2.0)),
        2.0,
        BORDER,
    );
    if thumb_x > track_x0 {
        p.rect_filled(
            egui::Rect::from_min_max(egui::pos2(track_x0, cy - 2.0), egui::pos2(thumb_x, cy + 2.0)),
            2.0,
            WIN_ACCENT,
        );
    }

    if resp.hovered() || resp.dragged() {
        p.circle_filled(
            egui::pos2(thumb_x, cy),
            10.5,
            Color32::from_rgba_unmultiplied(78, 200, 184, 38),
        );
    }
    p.circle_filled(egui::pos2(thumb_x, cy), 6.5, FG);
    p.circle_stroke(
        egui::pos2(thumb_x, cy),
        6.5,
        Stroke::new(1.5_f32, WIN_ACCENT),
    );
    let _ = id_salt;
    changed
}

pub fn sleek_slider_u32(
    ui: &mut egui::Ui,
    id_salt: &str,
    value: &mut u32,
    range: std::ops::RangeInclusive<u32>,
    step: u32,
    width: f32,
) -> bool {
    let min = *range.start();
    let max = *range.end();
    let span = (max - min).max(1) as f32;
    let mut frac = (*value - min) as f32 / span;
    if sleek_slider_raw(ui, id_salt, &mut frac, width) {
        let raw = min as f32 + frac * span;
        let stepped = if step > 1 {
            ((raw / step as f32).round() as u32) * step
        } else {
            raw.round() as u32
        };
        let clamped = stepped.clamp(min, max);
        if clamped != *value {
            *value = clamped;
            return true;
        }
    }
    false
}

pub fn sleek_slider_usize(
    ui: &mut egui::Ui,
    id_salt: &str,
    value: &mut usize,
    range: std::ops::RangeInclusive<usize>,
    width: f32,
) -> bool {
    let min = *range.start();
    let max = *range.end();
    let span = (max - min).max(1) as f32;
    let mut frac = (*value - min) as f32 / span;
    if sleek_slider_raw(ui, id_salt, &mut frac, width) {
        let clamped = (min as f32 + frac * span).round() as usize;
        let clamped = clamped.clamp(min, max);
        if clamped != *value {
            *value = clamped;
            return true;
        }
    }
    false
}
