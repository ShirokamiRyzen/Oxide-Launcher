use crate::app::OxideApp;
use crate::models::{GithubRelease, ReleaseAsset};
use crate::ui::icons::UiIcon;
use crate::ui::mods_view::render_clean_markdown;
use crate::ui::{
    BORDER_HOVER, DESTRUCTIVE, FG, MUTED_FG, SUCCESS, badge, card_frame, icon_button,
    outline_button, primary_button, status_badge,
};
use crate::updater::{RELEASES_WEB_URL, current_version, parse_semver};
use egui::{RichText, ScrollArea, Stroke};

pub fn draw_updates(app: &mut OxideApp, ui: &mut egui::Ui) {
    let cur = current_version();

    ui.horizontal(|ui| {
        ui.heading(RichText::new("Updates").size(20.0).strong().color(FG));
        badge(ui, &format!("v{}", cur));

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if app.updates_loading {
                ui.spinner();
            } else if icon_button(ui, UiIcon::Refresh, "Check for Updates").clicked() {
                app.check_for_updates();
            }
            if icon_button(ui, UiIcon::ExternalLink, "GitHub Releases").clicked() {
                let _ = open::that(RELEASES_WEB_URL);
            }
        });
    });

    ui.add_space(12.0);

    let mut download_asset: Option<ReleaseAsset> = None;

    // Status Banner Card
    if app.updates_loading && !app.updates_checked {
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(
                    RichText::new("Checking GitHub Releases for updates...")
                        .size(13.0)
                        .color(MUTED_FG),
                );
            });
        });
    } else if let Some(err) = app.updates_error.clone() {
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Could not check updates: {}", err))
                        .size(13.0)
                        .color(DESTRUCTIVE),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(outline_button("Retry")).clicked() {
                        app.check_for_updates();
                    }
                });
            });
        });
    } else if let Some(avail) = app.update_available.clone() {
        card_frame()
            .stroke(Stroke::new(1.0_f32, BORDER_HOVER))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            status_badge(ui, "Update Available", SUCCESS);
                            ui.label(
                                RichText::new(release_title(&avail))
                                    .strong()
                                    .size(15.0)
                                    .color(FG),
                            );
                            badge(ui, &avail.tag_name);
                        });
                        if let Some(date) = format_date(&avail.published_at) {
                            ui.label(
                                RichText::new(format!("Released on {}", date))
                                    .size(11.5)
                                    .color(MUTED_FG),
                            );
                        }
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(exe_asset) = find_installer_asset(&avail) {
                            if app.downloading_update {
                                ui.spinner();
                                ui.label(
                                    RichText::new("Downloading...")
                                        .size(12.0)
                                        .color(MUTED_FG),
                                );
                            } else if ui.add(primary_button("Download & Install")).clicked() {
                                download_asset = Some(exe_asset);
                            }
                        }
                        if icon_button(ui, UiIcon::ExternalLink, "Open Release on GitHub").clicked() {
                            let _ = open::that(&avail.html_url);
                        }
                    });
                });

                if !avail.body.trim().is_empty() {
                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(6.0);
                    render_clean_markdown(ui, &avail.body);
                }
            });
    } else {
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                status_badge(ui, "Up to date", SUCCESS);
                ui.label(
                    RichText::new(format!(
                        "You are running the latest version (v{}).",
                        cur
                    ))
                    .size(13.0)
                    .color(FG),
                );
            });
        });
    }

    ui.add_space(14.0);
    ui.label(
        RichText::new("Version History & Changelogs")
            .strong()
            .size(13.5)
            .color(MUTED_FG),
    );
    ui.add_space(6.0);

    ScrollArea::vertical()
        .id_salt("updates_history_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if app.releases.is_empty() && !app.updates_loading {
                card_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("No published releases found on GitHub yet.")
                            .color(MUTED_FG),
                    );
                });
                return;
            }

            let cur_sem = parse_semver(cur);
            for (idx, rel) in app.releases.iter().enumerate() {
                let is_current = parse_semver(&rel.tag_name) == cur_sem;
                let is_latest = idx == 0;

                card_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(release_title(rel))
                                .strong()
                                .size(14.0)
                                .color(FG),
                        );
                        badge(ui, &rel.tag_name);
                        if is_latest {
                            status_badge(ui, "Latest", SUCCESS);
                        }
                        if is_current {
                            badge(ui, "Current");
                        }
                        if rel.prerelease {
                            badge(ui, "Pre-release");
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(ui, UiIcon::ExternalLink, "View on GitHub").clicked() {
                                let _ = open::that(&rel.html_url);
                            }
                            if let Some(date) = format_date(&rel.published_at) {
                                ui.label(RichText::new(date).size(11.5).color(MUTED_FG));
                            }
                        });
                    });

                    if !rel.body.trim().is_empty() {
                        ui.add_space(6.0);
                        render_clean_markdown(ui, &rel.body);
                    } else {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("No changelog notes provided.")
                                .size(12.0)
                                .color(MUTED_FG),
                        );
                    }

                    if !rel.assets.is_empty() {
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            for asset in &rel.assets {
                                let label = if asset.size > 0 {
                                    format!(
                                        "{} ({:.1} MB)",
                                        asset.name,
                                        asset.size as f64 / (1024.0 * 1024.0)
                                    )
                                } else {
                                    asset.name.clone()
                                };
                                if asset.name.to_lowercase().ends_with(".exe") {
                                    if ui.add(outline_button(&label)).clicked() {
                                        download_asset = Some(asset.clone());
                                    }
                                } else if ui.add(outline_button(&label)).clicked() {
                                    let _ = open::that(&asset.browser_download_url);
                                }
                            }
                        });
                    }
                });
                ui.add_space(8.0);
            }
        });

    if let Some(asset) = download_asset {
        app.download_and_launch_update(asset);
    }
}

fn release_title(rel: &GithubRelease) -> &str {
    let t = rel.name.trim();
    if t.is_empty() {
        &rel.tag_name
    } else {
        t
    }
}

fn format_date(iso: &str) -> Option<&str> {
    iso.split('T').next().filter(|s| !s.is_empty())
}

fn find_installer_asset(rel: &GithubRelease) -> Option<ReleaseAsset> {
    rel.assets
        .iter()
        .find(|a| a.name.to_lowercase().ends_with(".exe"))
        .cloned()
}
