use crate::app::{NavTab, OxideApp};
use crate::models::AccountKind;
use crate::ui::icons::{draw_account_avatar, draw_oxide_logo, paint_nav_icon};
use crate::ui::{
    BORDER, BORDER_HOVER, FG, HOVER, MUTED, MUTED_FG, PRIMARY_BG, SUCCESS, badge, lerp_color,
};
use egui::{Color32, Margin, RichText, Sense, Stroke, Vec2};

pub fn draw_sidebar(app: &mut OxideApp, ctx: &egui::Context) {
    egui::SidePanel::left("sidebar")
        .exact_width(196.0)
        .resizable(false)
        .frame(
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(16, 19, 24, 215))
                .inner_margin(Margin::same(14))
                .stroke(Stroke::new(1.0_f32, BORDER)),
        )
        .show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                draw_oxide_logo(ui, 20.0);
                ui.add_space(2.0);
                ui.label(RichText::new("Oxide").size(16.0).strong().color(FG));
                badge(ui, env!("CARGO_PKG_VERSION"));
            });
            ui.add_space(16.0);

            ui.spacing_mut().item_spacing.y = 6.0;
            nav_item(ui, &mut app.active_tab, NavTab::Instances, "Instances", false);
            nav_item(ui, &mut app.active_tab, NavTab::Runtimes, "Runtimes", false);
            nav_item(ui, &mut app.active_tab, NavTab::Accounts, "Accounts", false);
            nav_item(ui, &mut app.active_tab, NavTab::Settings, "Settings", false);
            nav_item(
                ui,
                &mut app.active_tab,
                NavTab::Updates,
                "Updates",
                app.update_available.is_some(),
            );

            // Push bottom account card down cleanly without bottom_up layout stretching
            let card_height = 54.0;
            let spacer = (ui.available_height() - card_height - 4.0).max(8.0);
            ui.add_space(spacer);

            let active_acc = app.config.active_account().cloned();
            let card_resp = egui::Frame::new()
                .fill(MUTED)
                .corner_radius(6)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if let Some(acc) = active_acc {
                        let provider = match &acc.kind {
                            AccountKind::Offline => "Offline",
                            AccountKind::Official { .. } => "Microsoft",
                            AccountKind::Yggdrasil { api_url, .. } => {
                                if api_url.to_lowercase().contains("ely.by") {
                                    "Ely.by"
                                } else if api_url.to_lowercase().contains("littleskin") {
                                    "LittleSkin"
                                } else {
                                    "Yggdrasil"
                                }
                            }
                        };
                        ui.horizontal(|ui| {
                            let head = app.account_heads.get(&acc.id).map(|v| v.as_slice());
                            draw_account_avatar(ui, &acc, head, 26.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&acc.username)
                                            .strong()
                                            .size(12.5)
                                            .color(FG),
                                    )
                                    .truncate(),
                                );
                                ui.label(RichText::new(provider).size(11.0).color(MUTED_FG));
                            });
                        });
                    } else {
                        ui.label(RichText::new("No account").strong().size(12.5).color(FG));
                        ui.label(RichText::new("Add in Accounts").size(11.0).color(MUTED_FG));
                    }
                })
                .response
                .interact(Sense::click());
            let card_resp = card_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            if card_resp.hovered() {
                ui.painter().rect_stroke(
                    card_resp.rect,
                    6.0,
                    Stroke::new(1.0_f32, BORDER_HOVER),
                    egui::StrokeKind::Inside,
                );
            }
            if card_resp.clicked() {
                app.active_tab = NavTab::Accounts;
            }
        });
}

fn nav_item(
    ui: &mut egui::Ui,
    current: &mut NavTab,
    target: NavTab,
    label: &str,
    has_badge_dot: bool,
) {
    let selected = *current == target;
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), 34.0),
        Sense::click(),
    );
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

    let sel_t = ui
        .ctx()
        .animate_bool_with_time(ui.id().with(("nav_sel", label)), selected, 0.14);
    let hover_t = ui.ctx().animate_bool_with_time(
        ui.id().with(("nav_hov", label)),
        resp.hovered() && !selected,
        0.10,
    );

    let fill = lerp_color(
        lerp_color(Color32::TRANSPARENT, HOVER.linear_multiply(0.55), hover_t),
        MUTED,
        sel_t,
    );
    let text_color = lerp_color(MUTED_FG, FG, sel_t.max(hover_t));

    let p = ui.painter();
    p.rect_filled(rect, 6.0, fill);
    if sel_t > 0.01 {
        let border_col = lerp_color(Color32::TRANSPARENT, BORDER, sel_t);
        p.rect_stroke(
            rect,
            6.0,
            Stroke::new(1.0_f32, border_col),
            egui::StrokeKind::Inside,
        );
        // Crisp animated left indicator pill
        let bar_h = 16.0 * sel_t;
        let bar_rect = egui::Rect::from_center_size(
            egui::pos2(rect.min.x + 5.0, rect.center().y),
            Vec2::new(2.5, bar_h),
        );
        p.rect_filled(bar_rect, 1.5, lerp_color(Color32::TRANSPARENT, PRIMARY_BG, sel_t));
    }

    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.min.x + 22.0, rect.center().y),
        Vec2::splat(15.0),
    );
    paint_nav_icon(p, icon_rect, target, text_color);

    let galley = p.layout_no_wrap(
        label.to_string(),
        egui::FontId::proportional(13.0),
        text_color,
    );
    p.galley(
        egui::pos2(rect.min.x + 40.0, rect.center().y - galley.size().y * 0.5),
        galley,
        text_color,
    );

    if has_badge_dot {
        p.circle_filled(
            egui::pos2(rect.max.x - 14.0, rect.center().y),
            3.5,
            SUCCESS,
        );
    }

    if resp.clicked() {
        *current = target;
    }
}
