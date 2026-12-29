use crate::app::{ConfirmAction, OxideApp};
use crate::minecraft::runtime::{GRAALVM_CATALOG, TEMURIN_CATALOG, ZULU_CATALOG};
use crate::models::JavaVendor;
use crate::ui::icons::{UiIcon, draw_java_icon};
use crate::ui::{
    FG, MUTED_FG, badge, card_frame, destructive_icon_button, icon_button, outline_button,
    primary_button, segmented_tabs,
};
use egui::{RichText, ScrollArea};

pub fn draw_runtimes(app: &mut OxideApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.heading(RichText::new("Runtimes").size(20.0).strong().color(FG));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icon_button(ui, UiIcon::Refresh, "Rescan Java Runtimes").clicked() {
                app.refresh_runtimes();
            }
        });
    });

    ui.add_space(12.0);

    ScrollArea::vertical().show(ui, |ui| {
        // Section 1: Installed Runtimes
        ui.label(RichText::new("Installed").strong().size(13.0).color(MUTED_FG));
        ui.add_space(6.0);

        if app.managed_runtimes.is_empty() && app.detected_java.is_empty() {
            card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("No Java runtimes found. Download one below.")
                        .color(MUTED_FG),
                );
            });
        } else {
            let mut delete_target: Option<(String, std::path::PathBuf)> = None;
            let mut set_default_path: Option<String> = None;

            for rt in &app.managed_runtimes {
                let exe_str = rt.java_exe.to_string_lossy().to_string();
                let is_default = app.config.java_path.as_deref() == Some(exe_str.as_str());

                card_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        draw_java_icon(ui, Some(rt.vendor), 26.0);
                        ui.add_space(2.0);
                        ui.vertical(|ui| {
                            ui.set_max_width((ui.available_width() - 185.0).max(160.0));
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "{} {}",
                                        rt.vendor.display_name(),
                                        rt.major_version
                                    ))
                                    .strong()
                                    .size(14.0)
                                    .color(FG),
                                );
                                badge(ui, "Managed");
                                badge(ui, &rt.raw_version);
                            });
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&exe_str)
                                        .monospace()
                                        .size(11.5)
                                        .color(MUTED_FG),
                                )
                                .truncate(),
                            );
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if destructive_icon_button(ui, UiIcon::Trash, "Delete Runtime").clicked() {
                                delete_target = Some((
                                    format!("{} Java {}", rt.vendor.display_name(), rt.major_version),
                                    rt.dir.clone(),
                                ));
                            }
                            if is_default {
                                badge(ui, "Default");
                            } else if ui.add(outline_button("Set Default")).clicked() {
                                set_default_path = Some(exe_str);
                            }
                        });
                    });
                });
                ui.add_space(6.0);
            }

            for sys in &app.detected_java {
                let exe_str = sys.path.to_string_lossy().to_string();
                let is_default = app.config.java_path.as_deref() == Some(exe_str.as_str());

                card_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        draw_java_icon(ui, None, 26.0);
                        ui.add_space(2.0);
                        ui.vertical(|ui| {
                            ui.set_max_width((ui.available_width() - 140.0).max(160.0));
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(format!("Java {}", sys.major_version))
                                        .strong()
                                        .size(14.0)
                                        .color(FG),
                                );
                                badge(ui, "System");
                            });
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&exe_str)
                                        .monospace()
                                        .size(11.5)
                                        .color(MUTED_FG),
                                )
                                .truncate(),
                            );
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if is_default {
                                badge(ui, "Default");
                            } else if ui.add(outline_button("Set Default")).clicked() {
                                set_default_path = Some(exe_str);
                            }
                        });
                    });
                });
                ui.add_space(6.0);
            }

            if let Some(p) = set_default_path {
                app.config.java_path = Some(p);
                let _ = app.config.save();
            }
            if let Some((label, dir)) = delete_target {
                app.confirm_action = Some(ConfirmAction::DeleteRuntime { label, dir });
            }
        }

        ui.add_space(16.0);

        // Section 2: Download Runtime
        ui.horizontal(|ui| {
            ui.label(RichText::new("Download Runtime").strong().size(13.0).color(MUTED_FG));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                segmented_tabs(
                    ui,
                    &mut app.runtime_vendor_tab,
                    &[
                        (JavaVendor::Temurin, "Eclipse Temurin"),
                        (JavaVendor::Zulu, "Azul Zulu"),
                        (JavaVendor::GraalVM, "GraalVM"),
                    ],
                );
            });
        });
        ui.add_space(8.0);

        let catalog = match app.runtime_vendor_tab {
            JavaVendor::Temurin => &TEMURIN_CATALOG[..],
            JavaVendor::Zulu => &ZULU_CATALOG[..],
            JavaVendor::GraalVM => &GRAALVM_CATALOG[..],
        };

        let mut install_req: Option<(JavaVendor, u32)> = None;

        for entry in catalog {
            let expected_id = format!("{}-{}", app.runtime_vendor_tab.slug(), entry.major);
            let already_installed = app.managed_runtimes.iter().any(|r| r.id == expected_id);
            let busy = app.installing_runtime;

            card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    draw_java_icon(ui, Some(app.runtime_vendor_tab), 24.0);
                    ui.add_space(2.0);
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{} {}",
                                    app.runtime_vendor_tab.display_name(),
                                    entry.major
                                ))
                                .strong()
                                .size(14.0)
                                .color(FG),
                            );
                            badge(ui, entry.mc_hint);
                        });
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if already_installed {
                            badge(ui, "Installed");
                        } else {
                            ui.add_enabled_ui(!busy, |ui| {
                                if ui.add(primary_button("Download")).clicked() {
                                    install_req = Some((app.runtime_vendor_tab, entry.major));
                                }
                            });
                        }
                    });
                });
            });
            ui.add_space(6.0);
        }

        if let Some((vendor, major)) = install_req {
            app.install_runtime(vendor, major);
        }
    });
}
