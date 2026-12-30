use crate::app::OxideApp;
use crate::models::JvmPreset;
use crate::ui::{
    BORDER, BORDER_HOVER, DESTRUCTIVE, FG, HOVER, MUTED, MUTED_FG, WIN_ACCENT, badge, card_frame,
    modal_backdrop_and_offset, outline_button, primary_button, secondary_button, segmented_tabs,
    sleek_slider_u32, sleek_slider_usize, toggle_switch,
};
use egui::{RichText, ScrollArea, Stroke};

fn preset_pill(ui: &mut egui::Ui, label: &str, active: bool) -> bool {
    let (fill, text_col, stroke_col) = if active {
        (HOVER, FG, WIN_ACCENT)
    } else {
        (MUTED, MUTED_FG, BORDER)
    };
    ui.add(
        egui::Button::new(RichText::new(label).size(11.5).color(text_col))
            .fill(fill)
            .stroke(Stroke::new(1.0_f32, stroke_col))
            .corner_radius(5.0)
            .min_size(egui::vec2(0.0, 24.0)),
    )
    .clicked()
}

fn setting_switch_row(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: &str,
    value: &mut bool,
) -> bool {
    let mut changed = false;
    let text_max_w = (ui.available_width() - 56.0).max(120.0);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_max_width(text_max_w);
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(RichText::new(title).size(13.0).color(FG));
            ui.add(
                egui::Label::new(RichText::new(subtitle).size(11.5).color(MUTED_FG)).wrap(),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if toggle_switch(ui, value).changed() {
                changed = true;
            }
        });
    });
    changed
}

pub fn draw_settings(app: &mut OxideApp, ui: &mut egui::Ui) {
    ui.heading(RichText::new("Settings").size(20.0).strong().color(FG));
    ui.add_space(12.0);

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.columns(2, |cols| {
                // Left column: Storage & Java + Memory & Downloads
                cols[0].vertical(|ui| {
                    let col_w = (ui.available_width() - 8.0).max(220.0);
                    ui.set_max_width(col_w);

                    card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("Storage & Java").strong().size(14.0).color(FG));
                        ui.add_space(8.0);

                        ui.label(RichText::new("Data Directory").size(12.0).color(MUTED_FG));
                        egui::Frame::new()
                            .fill(MUTED)
                            .corner_radius(6)
                            .stroke(Stroke::new(1.0_f32, BORDER))
                            .inner_margin(egui::Margin::symmetric(10, 7))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(
                                            app.config.data_dir.to_string_lossy().as_ref(),
                                        )
                                        .monospace()
                                        .size(11.5)
                                        .color(FG),
                                    )
                                    .truncate(),
                                );
                            });
                        ui.horizontal(|ui| {
                            if ui.add(outline_button("Open Folder")).clicked() {
                                let _ = open::that(&app.config.data_dir);
                            }
                            if ui.add(outline_button("Change...")).clicked()
                                && let Some(path) = rfd::FileDialog::new()
                                    .set_directory(&app.config.data_dir)
                                    .pick_folder()
                            {
                                app.prompt_change_data_dir(path);
                            }
                        });

                        ui.add_space(10.0);
                        ui.label(
                            RichText::new("Default Java Runtime")
                                .size(12.0)
                                .color(MUTED_FG),
                        );
                        let current_label: String = match app
                            .config
                            .java_path
                            .as_deref()
                            .filter(|s| !s.is_empty())
                        {
                            None => "Auto-select (Managed first)".to_string(),
                            Some(p) => {
                                if let Some(rt) = app
                                    .managed_runtimes
                                    .iter()
                                    .find(|r| r.java_exe.to_string_lossy() == p)
                                {
                                    format!(
                                        "{} {} (Managed)",
                                        rt.vendor.display_name(),
                                        rt.major_version
                                    )
                                } else if let Some(j) = app
                                    .detected_java
                                    .iter()
                                    .find(|j| j.path.to_string_lossy() == p)
                                {
                                    format!("Java {} (System)", j.major_version)
                                } else {
                                    p.to_string()
                                }
                            }
                        };

                        egui::ComboBox::from_id_salt("java_combo")
                            .selected_text(current_label)
                            .truncate()
                            .width(ui.available_width())
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_label(
                                        app.config.java_path.is_none(),
                                        "Auto-select (Managed first)",
                                    )
                                    .clicked()
                                {
                                    app.config.java_path = None;
                                    let _ = app.config.save();
                                }
                                for rt in &app.managed_runtimes {
                                    let p_str = rt.java_exe.to_string_lossy().to_string();
                                    let label = format!(
                                        "{} {} [Managed] ({})",
                                        rt.vendor.display_name(),
                                        rt.major_version,
                                        p_str
                                    );
                                    let selected =
                                        app.config.java_path.as_deref() == Some(p_str.as_str());
                                    if ui.selectable_label(selected, label).clicked() {
                                        app.config.java_path = Some(p_str);
                                        let _ = app.config.save();
                                    }
                                }
                                for j in &app.detected_java {
                                    let p_str = j.path.to_string_lossy().to_string();
                                    let label =
                                        format!("Java {} [System] ({})", j.major_version, p_str);
                                    let selected =
                                        app.config.java_path.as_deref() == Some(p_str.as_str());
                                    if ui.selectable_label(selected, label).clicked() {
                                        app.config.java_path = Some(p_str);
                                        let _ = app.config.save();
                                    }
                                }
                            });

                        ui.horizontal(|ui| {
                            if ui.add(outline_button("Browse...")).clicked()
                                && let Some(path) = rfd::FileDialog::new().pick_file()
                            {
                                app.config.java_path = Some(path.to_string_lossy().to_string());
                                let _ = app.config.save();
                            }
                            if ui.add(outline_button("Rescan")).clicked() {
                                app.refresh_runtimes();
                            }
                        });
                    });

                    ui.add_space(10.0);

                    card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("Memory & Downloads")
                                .strong()
                                .size(14.0)
                                .color(FG),
                        );
                        ui.add_space(8.0);

                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Default Memory").size(12.5).color(FG));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    badge(
                                        ui,
                                        &format!(
                                            "{} MB ({:.1} GB)",
                                            app.config.default_ram_mb,
                                            app.config.default_ram_mb as f32 / 1024.0
                                        ),
                                    );
                                },
                            );
                        });
                        if sleek_slider_u32(
                            ui,
                            "ram_slider",
                            &mut app.config.default_ram_mb,
                            1024..=16384,
                            512,
                            ui.available_width(),
                        ) {
                            let _ = app.config.save();
                        }
                        ui.horizontal(|ui| {
                            for (mb, label) in [
                                (2048, "2 GB"),
                                (4096, "4 GB"),
                                (6144, "6 GB"),
                                (8192, "8 GB"),
                            ] {
                                if preset_pill(ui, label, app.config.default_ram_mb == mb) {
                                    app.config.default_ram_mb = mb;
                                    let _ = app.config.save();
                                }
                            }
                        });

                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Concurrent Downloads").size(12.5).color(FG));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    badge(ui, &format!("{} streams", app.config.max_concurrent_downloads));
                                },
                            );
                        });
                        if sleek_slider_usize(
                            ui,
                            "dl_slider",
                            &mut app.config.max_concurrent_downloads,
                            1..=16,
                            ui.available_width(),
                        ) {
                            let _ = app.config.save();
                        }
                    });

                    ui.add_space(10.0);

                    card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Discord Rich Presence")
                                    .strong()
                                    .size(14.0)
                                    .color(FG),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    badge(ui, app.discord_rpc.status().label());
                                },
                            );
                        });
                        ui.add_space(8.0);

                        if setting_switch_row(
                            ui,
                            "Enable Rich Presence",
                            "Show MC version, mod loader & playtime on Discord",
                            &mut app.config.discord_rpc,
                        ) {
                            let _ = app.config.save();
                            app.discord_rpc.set_enabled(app.config.discord_rpc);
                        }

                        ui.add_space(10.0);
                        ui.label(
                            RichText::new("Discord Application ID")
                                .size(12.0)
                                .color(MUTED_FG),
                        );
                        let hint = if crate::discord::DEFAULT_DISCORD_CLIENT_ID.is_empty() {
                            "Paste your Discord Application ID"
                        } else {
                            "Using built-in Oxide Launcher ID (optional override)"
                        };
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut app.config.discord_client_id)
                                    .desired_width(f32::INFINITY)
                                    .hint_text(hint),
                            )
                            .changed()
                        {
                            let _ = app.config.save();
                            app.discord_rpc
                                .set_client_id(app.config.discord_client_id.clone());
                        }
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new("Create an app named \"Oxide Launcher\" in Discord:")
                                    .size(11.0)
                                    .color(MUTED_FG),
                            );
                            if ui.add(outline_button("Developer Portal")).clicked() {
                                let _ = open::that("https://discord.com/developers/applications");
                            }
                        });
                    });
                });

                // Right column: Minecraft Display + Performance & JVM
                cols[1].vertical(|ui| {
                    card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("Minecraft Display")
                                .strong()
                                .size(14.0)
                                .color(FG),
                        );
                        ui.add_space(8.0);

                        if setting_switch_row(
                            ui,
                            "Fullscreen Mode",
                            "Launch Minecraft directly in fullscreen",
                            &mut app.config.fullscreen,
                        ) {
                            let _ = app.config.save();
                        }

                        ui.add_space(10.0);
                        ui.label(RichText::new("Window Resolution").size(12.0).color(MUTED_FG));
                        ui.horizontal(|ui| {
                            let w_changed = ui
                                .add(
                                    egui::DragValue::new(&mut app.config.window_width)
                                        .range(640..=7680)
                                        .speed(10.0)
                                        .suffix(" px"),
                                )
                                .changed();
                            ui.label(RichText::new("×").color(MUTED_FG));
                            let h_changed = ui
                                .add(
                                    egui::DragValue::new(&mut app.config.window_height)
                                        .range(480..=4320)
                                        .speed(10.0)
                                        .suffix(" px"),
                                )
                                .changed();
                            if w_changed || h_changed {
                                let _ = app.config.save();
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            for (w, h, label) in [
                                (1280, 720, "1280×720"),
                                (1600, 900, "1600×900"),
                                (1920, 1080, "1920×1080"),
                                (2560, 1440, "2560×1440"),
                            ] {
                                let active = app.config.window_width == w
                                    && app.config.window_height == h;
                                if preset_pill(ui, label, active) {
                                    app.config.window_width = w;
                                    app.config.window_height = h;
                                    let _ = app.config.save();
                                }
                            }
                        });
                    });

                    ui.add_space(10.0);

                    card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("Performance & JVM")
                                .strong()
                                .size(14.0)
                                .color(FG),
                        );
                        ui.add_space(8.0);

                        ui.label(RichText::new("JVM GC Preset").size(12.0).color(MUTED_FG));
                        if segmented_tabs(
                            ui,
                            &mut app.config.jvm_preset,
                            &[
                                (JvmPreset::OptimizedG1, "Optimized G1GC"),
                                (JvmPreset::LowLatencyZgc, "ZGC (Java 21+)"),
                                (JvmPreset::Default, "Default"),
                            ],
                        ) {
                            let _ = app.config.save();
                        }

                        ui.add_space(10.0);
                        if setting_switch_row(
                            ui,
                            "CPU Priority Boost",
                            "Run Minecraft at Above Normal priority",
                            &mut app.config.high_priority,
                        ) {
                            let _ = app.config.save();
                        }

                        ui.add_space(8.0);
                        if setting_switch_row(
                            ui,
                            "Prefer Dedicated GPU",
                            "Request high-performance GPU on hybrid laptops",
                            &mut app.config.prefer_dgpu,
                        ) {
                            let _ = app.config.save();
                        }

                        ui.add_space(8.0);
                        if setting_switch_row(
                            ui,
                            "Minimize Launcher on Launch",
                            "Hide launcher window while game is running",
                            &mut app.config.hide_on_launch,
                        ) {
                            let _ = app.config.save();
                        }

                        ui.add_space(10.0);
                        ui.label(
                            RichText::new("Extra JVM Arguments (optional)")
                                .size(12.0)
                                .color(MUTED_FG),
                        );
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut app.config.custom_jvm_args)
                                    .desired_width(f32::INFINITY)
                                    .hint_text("-XX:+UseStringDeduplication ..."),
                            )
                            .changed()
                        {
                            let _ = app.config.save();
                        }
                    });
                });
            });
            ui.add_space(8.0);
        });
    let _ = BORDER_HOVER;
}

pub fn draw_data_dir_modal(app: &mut OxideApp, ctx: &egui::Context) {
    let (t, y_offset) = modal_backdrop_and_offset(ctx, "data_dir_modal", app.data_dir_modal.open);
    if !app.data_dir_modal.open {
        return;
    }

    let Some(new_path) = app.data_dir_modal.target_path.clone() else {
        app.data_dir_modal.open = false;
        return;
    };

    let mut open = true;
    egui::Window::new("Change Data Directory")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, y_offset))
        .order(egui::Order::Foreground)
        .default_width(460.0)
        .show(ctx, |ui| {
            ui.multiply_opacity(t);
            ui.label(
                RichText::new(
                    "Move existing game data (instances, libraries, assets, runtimes) to the new folder?",
                )
                .color(FG),
            );
            ui.add_space(8.0);

            egui::Frame::new()
                .fill(MUTED)
                .corner_radius(6)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("Current").size(11.0).color(MUTED_FG));
                    ui.label(
                        RichText::new(app.config.data_dir.to_string_lossy().as_ref())
                            .monospace()
                            .size(11.5)
                            .color(FG),
                    );
                    ui.add_space(4.0);
                    ui.label(RichText::new("New").size(11.0).color(MUTED_FG));
                    ui.label(
                        RichText::new(new_path.to_string_lossy().as_ref())
                            .monospace()
                            .size(11.5)
                            .color(FG),
                    );
                });

            if let Some(err) = &app.data_dir_modal.error {
                ui.add_space(8.0);
                ui.label(RichText::new(err).size(12.0).color(DESTRUCTIVE));
            }

            ui.add_space(12.0);
            let busy = app.data_dir_modal.moving;
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!busy, |ui| {
                    if ui.add(primary_button("Move Data & Switch")).clicked() {
                        app.apply_data_dir_move();
                    }
                    if ui.add(secondary_button("Switch Only")).clicked() {
                        app.apply_data_dir_switch_only();
                    }
                    if ui.add(outline_button("Cancel")).clicked() {
                        app.data_dir_modal.open = false;
                    }
                });
                if busy {
                    ui.spinner();
                    ui.label(RichText::new("Moving data...").size(12.0).color(MUTED_FG));
                }
            });
        });

    if !open && !app.data_dir_modal.moving {
        app.data_dir_modal.open = false;
    }
}
