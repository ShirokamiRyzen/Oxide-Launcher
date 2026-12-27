use crate::app::{AccountFormMode, ConfirmAction, OxideApp};
use crate::auth::yggdrasil::YggdrasilPreset;
use crate::models::AccountKind;
use crate::ui::icons::{UiIcon, draw_account_avatar, draw_preset_icon};
use crate::ui::skin_viewer::{SkinViewerAction, draw_skin_viewer};
use crate::ui::{
    BORDER, BORDER_HOVER, DESTRUCTIVE, FG, MUTED, MUTED_FG, SUCCESS, badge, card_frame,
    destructive_icon_button, icon_button, modal_backdrop_and_offset, outline_button,
    primary_button, secondary_button, segmented_tabs, status_badge,
};
use egui::{RichText, ScrollArea, Stroke};

pub fn draw_accounts(app: &mut OxideApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.heading(RichText::new("Accounts").size(20.0).strong().color(FG));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.add(primary_button("+ Add Account")).clicked() {
                app.account_form.error = None;
                app.account_form.ms_device_code = None;
                app.account_form.busy = false;
                app.account_form.open = true;
            }
        });
    });
    ui.add_space(12.0);

    ui.columns(2, |cols| {
        // Left: Saved Accounts
        cols[0].vertical(|ui| {
            ui.set_max_width(ui.available_width() - 8.0);
            ui.label(RichText::new("Saved").strong().size(13.0).color(MUTED_FG));
            ui.add_space(6.0);

            ScrollArea::vertical()
                .id_salt("saved_accounts_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if app.config.accounts.is_empty() {
                        card_frame().show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new("No accounts added yet.").color(MUTED_FG));
                            ui.add_space(6.0);
                            if ui.add(primary_button("+ Add Account")).clicked() {
                                app.account_form.error = None;
                                app.account_form.ms_device_code = None;
                                app.account_form.busy = false;
                                app.account_form.open = true;
                            }
                        });
                    }

                    let mut set_active: Option<String> = None;
                    let mut set_preview: Option<String> = None;
                    let mut remove_acc: Option<(String, String)> = None;
                    let mut refresh_acc = None;
                    let mut fetch_tex_acc = None;

                    let multi_accounts = app.config.accounts.len() > 1;
                    let active_preview_id = app
                        .skin_viewer
                        .preview_account_id
                        .as_ref()
                        .filter(|id| app.config.accounts.iter().any(|a| &a.id == *id))
                        .cloned()
                        .or_else(|| app.config.active_account_id.clone())
                        .or_else(|| app.config.accounts.first().map(|a| a.id.clone()));

                    for acc in &app.config.accounts {
                        let is_active =
                            app.config.active_account_id.as_deref() == Some(acc.id.as_str());
                        let is_previewing =
                            active_preview_id.as_deref() == Some(acc.id.as_str());
                        let stroke = if is_active {
                            Stroke::new(1.0_f32, BORDER_HOVER)
                        } else {
                            Stroke::new(1.0_f32, BORDER)
                        };

                        let head = app.account_heads.get(&acc.id).map(|v| v.as_slice());
                        if !matches!(acc.kind, AccountKind::Offline)
                            && (head.is_none()
                                || !app.account_skins_raw.contains_key(&acc.id)
                                || !app.account_slim.contains_key(&acc.id))
                            && !app.textures_inflight.contains(&acc.id)
                        {
                            fetch_tex_acc = Some(acc.clone());
                        }

                        card_frame().stroke(stroke).show(ui, |ui| {
                            ui.set_width(ui.available_width());

                            // Top row: avatar + name + provider + Active/Use on right
                            ui.horizontal(|ui| {
                                draw_account_avatar(ui, acc, head, 36.0);
                                ui.add_space(4.0);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(&acc.username)
                                                .strong()
                                                .size(14.0)
                                                .color(FG),
                                        );
                                        badge(ui, provider_label(&acc.kind));
                                        if acc.custom_cape_path.is_some() {
                                            badge(ui, "Custom Cape");
                                        }
                                    });
                                    if let AccountKind::Yggdrasil { api_url, .. } = &acc.kind {
                                        let lower = api_url.to_lowercase();
                                        if !lower.contains("ely.by") && !lower.contains("littleskin") {
                                            let host = extract_host(api_url);
                                            ui.label(RichText::new(host).size(11.5).color(MUTED_FG));
                                        }
                                    }
                                });

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if is_active {
                                            status_badge(ui, "Active", SUCCESS);
                                        } else if ui.add(secondary_button("Use")).clicked() {
                                            set_active = Some(acc.id.clone());
                                        }
                                    },
                                );
                            });

                            ui.add_space(10.0);

                            // Bottom row: Preview (only if >1 account) on left, Refresh + Remove on right
                            ui.horizontal(|ui| {
                                if multi_accounts {
                                    if is_previewing {
                                        badge(ui, "Viewing");
                                    } else if ui.add(outline_button("Preview")).clicked() {
                                        set_preview = Some(acc.id.clone());
                                    }
                                }

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if destructive_icon_button(ui, UiIcon::Trash, "Remove Account").clicked() {
                                            remove_acc = Some((acc.id.clone(), acc.username.clone()));
                                        }
                                        if !matches!(acc.kind, AccountKind::Offline)
                                            && icon_button(ui, UiIcon::Refresh, "Refresh Account").clicked()
                                        {
                                            refresh_acc = Some(acc.clone());
                                        }
                                    },
                                );
                            });
                        });
                        ui.add_space(8.0);
                    }

                    if let Some(id) = set_active {
                        app.config.active_account_id = Some(id.clone());
                        app.skin_viewer.preview_account_id = Some(id);
                        app.skin_viewer.slim_override = None;
                        app.skin_viewer.invalidate_textures();
                        let _ = app.config.save();
                    }
                    if let Some(id) = set_preview {
                        app.skin_viewer.preview_account_id = Some(id);
                        app.skin_viewer.slim_override = None;
                        app.skin_viewer.invalidate_textures();
                    }
                    if let Some((id, username)) = remove_acc {
                        app.confirm_action = Some(ConfirmAction::RemoveAccount { id, username });
                    }
                    if let Some(acc) = refresh_acc {
                        match acc.kind {
                            AccountKind::Official { .. } => app.refresh_microsoft_account(acc),
                            AccountKind::Yggdrasil { .. } => app.refresh_yggdrasil_account(acc),
                            AccountKind::Offline => {}
                        }
                    } else if let Some(acc) = fetch_tex_acc {
                        app.fetch_account_textures_async(acc);
                    }
                });
        });

        // Right: 3D Skin + Cape Preview
        cols[1].vertical(|ui| {
            let preview_acc = app
                .skin_viewer
                .preview_account_id
                .as_ref()
                .and_then(|id| app.config.accounts.iter().find(|a| &a.id == id))
                .or_else(|| app.config.active_account())
                .or_else(|| app.config.accounts.first())
                .cloned();

            let (preview_label, skin_raw, cape_raw, acc_slim, has_custom_cape) =
                if let Some(acc) = &preview_acc {
                    (
                        acc.username.clone(),
                        app.account_skins_raw.get(&acc.id).map(|v| v.as_slice()),
                        app.account_capes_raw.get(&acc.id).map(|v| v.as_slice()),
                        app.account_slim.get(&acc.id).copied(),
                        acc.custom_cape_path.is_some(),
                    )
                } else {
                    ("Default Steve".to_string(), None, None, None, false)
                };

            let action = draw_skin_viewer(
                ui,
                &mut app.skin_viewer,
                &preview_label,
                skin_raw,
                cape_raw,
                acc_slim,
                preview_acc.is_some(),
                has_custom_cape,
            );

            if let Some(acc) = preview_acc {
                match action {
                    SkinViewerAction::PickCape(path) => {
                        app.set_account_custom_cape(&acc.id, Some(path));
                    }
                    SkinViewerAction::ClearCape => {
                        app.set_account_custom_cape(&acc.id, None);
                    }
                    SkinViewerAction::None => {}
                }
            }
        });
    });
}

pub fn draw_add_account_modal(app: &mut OxideApp, ctx: &egui::Context) {
    let (t, y_offset) = modal_backdrop_and_offset(ctx, "add_account", app.account_form.open);
    if !app.account_form.open {
        return;
    }

    let mut open = true;
    egui::Window::new("Add Account")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, y_offset))
        .order(egui::Order::Foreground)
        .default_width(380.0)
        .show(ctx, |ui| {
            ui.multiply_opacity(t);

            segmented_tabs(
                ui,
                &mut app.account_form.mode,
                &[
                    (AccountFormMode::Microsoft, "Microsoft"),
                    (AccountFormMode::Yggdrasil, "Third-Party"),
                    (AccountFormMode::Offline, "Offline"),
                ],
            );

            ui.add_space(12.0);

            match app.account_form.mode {
                AccountFormMode::Microsoft => {
                    if let Some(info) = app.account_form.ms_device_code.clone() {
                        ui.label(
                            RichText::new("Enter this code in your browser to sign in:")
                                .size(12.5)
                                .color(MUTED_FG),
                        );
                        ui.add_space(8.0);
                        egui::Frame::new()
                            .fill(MUTED)
                            .corner_radius(8)
                            .stroke(Stroke::new(1.0_f32, BORDER_HOVER))
                            .inner_margin(egui::Margin::symmetric(16, 12))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.vertical_centered(|ui| {
                                    ui.label(
                                        RichText::new(&info.user_code)
                                            .monospace()
                                            .strong()
                                            .size(22.0)
                                            .color(FG),
                                    );
                                });
                            });
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            if ui.add(primary_button("Copy Code & Open Browser")).clicked() {
                                ui.ctx().copy_text(info.user_code.clone());
                                let _ = open::that(&info.verification_uri);
                            }
                            if ui.add(outline_button("Cancel")).clicked() {
                                app.account_form.busy = false;
                                app.account_form.ms_device_code = None;
                                app.account_form.open = false;
                            }
                        });
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(
                                RichText::new("Waiting for Microsoft sign-in...")
                                    .size(12.0)
                                    .color(MUTED_FG),
                            );
                        });
                    } else {
                        ui.label(
                            RichText::new("Sign in with your official Microsoft / Xbox Live account that owns Minecraft: Java Edition.")
                                .size(12.5)
                                .color(MUTED_FG),
                        );
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            ui.add_enabled_ui(!app.account_form.busy, |ui| {
                                if ui.add(primary_button("Sign in with Microsoft")).clicked() {
                                    app.start_microsoft_login();
                                }
                            });
                            if ui.add(outline_button("Cancel")).clicked() {
                                app.account_form.open = false;
                            }
                            if app.account_form.busy {
                                ui.spinner();
                            }
                        });
                    }
                }
                AccountFormMode::Yggdrasil => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Provider").size(12.0).color(MUTED_FG));
                        draw_preset_icon(ui, app.account_form.preset, 16.0);
                    });
                    let prev = app.account_form.preset;
                    if segmented_tabs(
                        ui,
                        &mut app.account_form.preset,
                        &[
                            (YggdrasilPreset::ElyBy, "Ely.by"),
                            (YggdrasilPreset::LittleSkin, "LittleSkin"),
                            (YggdrasilPreset::Custom, "Custom"),
                        ],
                    ) && app.account_form.preset != prev
                    {
                        if app.account_form.preset != YggdrasilPreset::Custom {
                            app.account_form.api_url =
                                app.account_form.preset.default_url().to_string();
                        } else {
                            app.account_form.api_url.clear();
                        }
                    }

                    if app.account_form.preset == YggdrasilPreset::Custom {
                        ui.add_space(8.0);
                        ui.label(RichText::new("Auth Server URL").size(12.0).color(MUTED_FG));
                        ui.add(
                            egui::TextEdit::singleline(&mut app.account_form.api_url)
                                .desired_width(f32::INFINITY)
                                .hint_text("https://..."),
                        );
                    }

                    ui.add_space(8.0);
                    ui.label(RichText::new("Username or Email").size(12.0).color(MUTED_FG));
                    ui.add(
                        egui::TextEdit::singleline(&mut app.account_form.username)
                            .desired_width(f32::INFINITY),
                    );

                    ui.add_space(6.0);
                    ui.label(RichText::new("Password").size(12.0).color(MUTED_FG));
                    ui.add(
                        egui::TextEdit::singleline(&mut app.account_form.password)
                            .password(true)
                            .desired_width(f32::INFINITY),
                    );

                    ui.add_space(12.0);
                    let can_submit = !app.account_form.api_url.trim().is_empty()
                        && !app.account_form.username.trim().is_empty()
                        && !app.account_form.password.is_empty()
                        && !app.account_form.busy;

                    ui.horizontal(|ui| {
                        ui.add_enabled_ui(can_submit, |ui| {
                            if ui.add(primary_button("Sign In")).clicked() {
                                app.submit_yggdrasil_login();
                            }
                        });
                        if ui.add(outline_button("Cancel")).clicked() {
                            app.account_form.open = false;
                        }
                    });
                }
                AccountFormMode::Offline => {
                    ui.label(RichText::new("Username").size(12.0).color(MUTED_FG));
                    ui.add(
                        egui::TextEdit::singleline(&mut app.account_form.username)
                            .desired_width(f32::INFINITY)
                            .hint_text("Player"),
                    );
                    ui.add_space(12.0);

                    let can_submit = !app.account_form.username.trim().is_empty();
                    ui.horizontal(|ui| {
                        ui.add_enabled_ui(can_submit, |ui| {
                            if ui.add(primary_button("Add Offline Account")).clicked() {
                                app.submit_offline_login();
                            }
                        });
                        if ui.add(outline_button("Cancel")).clicked() {
                            app.account_form.open = false;
                        }
                    });
                }
            }

            if let Some(err) = &app.account_form.error {
                ui.add_space(8.0);
                ui.label(RichText::new(err).color(DESTRUCTIVE).size(12.0));
            }
        });

    if !open {
        app.account_form.open = false;
        app.account_form.busy = false;
        app.account_form.ms_device_code = None;
    }
}

fn provider_label(kind: &AccountKind) -> &'static str {
    match kind {
        AccountKind::Offline => "Offline",
        AccountKind::Official { .. } => "Microsoft",
        AccountKind::Yggdrasil { api_url, .. } => {
            let lower = api_url.to_lowercase();
            if lower.contains("ely.by") {
                "Ely.by"
            } else if lower.contains("littleskin") {
                "LittleSkin"
            } else {
                "Yggdrasil"
            }
        }
    }
}

fn extract_host(url: &str) -> String {
    url.trim_start_matches("https://")
        .trim_start_matches("http://")
        .split('/')
        .next()
        .unwrap_or(url)
        .to_string()
}
