use crate::app::{ConfirmAction, GameState, InstanceSubTab, OxideApp};
use crate::models::{ContentType, Instance, LoaderType, McVersionEntry};
use crate::ui::icons::{UiIcon, draw_loader_icon};
use crate::ui::mods_view::{draw_browse_tab, draw_content_tab};
use crate::ui::{
    BORDER, DESTRUCTIVE, FG, MUTED, MUTED_FG, badge, card_frame, destructive_icon_button,
    destructive_label_icon_button, icon_button, loading_primary_button, modal_backdrop_and_offset,
    outline_button, primary_button, primary_icon_button, segmented_tabs,
};
use egui::{RichText, ScrollArea, Stroke};

pub fn draw_instances(app: &mut OxideApp, ui: &mut egui::Ui) {
    if let Some(selected_id) = app.selected_instance_id.clone()
        && let Some(inst) = app.instances.iter().find(|i| i.id == selected_id).cloned()
    {
        draw_instance_detail(app, ui, &inst);
        return;
    }

    ui.horizontal(|ui| {
        ui.heading(RichText::new("Instances").size(20.0).strong().color(FG));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if primary_icon_button(ui, UiIcon::Plus, "New Instance").clicked() {
                app.open_create_modal();
            }
        });
    });

    ui.add_space(12.0);

    if app.instances.is_empty() {
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("No instances yet. Click '+ New Instance' to create one.")
                    .color(MUTED_FG),
            );
        });
        return;
    }

    let mut open_id = None;
    let mut launch_inst = None;
    let mut do_kill = false;

    ScrollArea::vertical().show(ui, |ui| {
        for inst in &app.instances {
            card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    draw_loader_icon(ui, inst.loader, 28.0);
                    ui.add_space(2.0);
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&inst.name)
                                    .strong()
                                    .size(15.0)
                                    .color(FG),
                            );
                            badge(ui, &inst.mc_version);
                            badge(ui, inst.loader.display_name());
                        });
                        if let Some(lv) = &inst.loader_version {
                            ui.label(RichText::new(lv).size(11.5).color(MUTED_FG));
                        }
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let is_launching = matches!(
                            &app.game_state,
                            GameState::Launching { instance_id } if instance_id == &inst.id
                        );
                        let is_running = matches!(
                            &app.game_state,
                            GameState::Running { instance_id, .. } if instance_id == &inst.id
                        );
                        if is_launching {
                            loading_primary_button(ui, "Loading...");
                        } else if is_running {
                            if destructive_label_icon_button(ui, UiIcon::Stop, "Kill").clicked() {
                                do_kill = true;
                            }
                        } else {
                            ui.add_enabled_ui(matches!(app.game_state, GameState::Idle), |ui| {
                                if primary_icon_button(ui, UiIcon::Play, "Play").clicked() {
                                    launch_inst = Some(inst.clone());
                                }
                            });
                        }
                        if ui.add(outline_button("Manage")).clicked() {
                            open_id = Some(inst.id.clone());
                        }
                    });
                });
            });
            ui.add_space(6.0);
        }
    });

    if do_kill {
        app.kill_running_game();
    }
    if let Some(id) = open_id {
        app.select_instance(&id);
    }
    if let Some(inst) = launch_inst {
        app.select_instance(&inst.id);
        app.launch_instance(&inst);
    }
}

fn draw_instance_detail(app: &mut OxideApp, ui: &mut egui::Ui, inst: &Instance) {
    ui.horizontal(|ui| {
        if icon_button(ui, UiIcon::ArrowLeft, "Back to Instances").clicked() {
            app.selected_instance_id = None;
            app.selected_mod_detail = None;
            app.mod_detail_history.clear();
            return;
        }
        ui.add_space(4.0);
        draw_loader_icon(ui, inst.loader, 22.0);
        ui.add(
            egui::Label::new(RichText::new(&inst.name).size(19.0).strong().color(FG)).truncate(),
        );
        badge(ui, &inst.mc_version);
        badge(ui, inst.loader.display_name());

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if destructive_icon_button(ui, UiIcon::Trash, "Delete Instance").clicked() {
                app.confirm_action = Some(ConfirmAction::DeleteInstance {
                    id: inst.id.clone(),
                    name: inst.name.clone(),
                    mc_version: inst.mc_version.clone(),
                });
            }
            if icon_button(ui, UiIcon::Folder, "Open Instance Folder").clicked() {
                let _ = open::that(app.config.instance_mc_dir(&inst.id));
            }
            if icon_button(ui, UiIcon::CopyMigrate, "Copy & Update to new MC version").clicked() {
                app.open_migrate_modal(inst);
            }

            let is_launching = matches!(
                &app.game_state,
                GameState::Launching { instance_id } if instance_id == &inst.id
            );
            let is_running = matches!(
                &app.game_state,
                GameState::Running { instance_id, .. } if instance_id == &inst.id
            );
            if is_launching {
                loading_primary_button(ui, "Loading...");
            } else if is_running {
                if destructive_label_icon_button(ui, UiIcon::Stop, "Kill").clicked() {
                    app.kill_running_game();
                }
            } else {
                ui.add_enabled_ui(matches!(app.game_state, GameState::Idle), |ui| {
                    if primary_icon_button(ui, UiIcon::Play, "Play").clicked() {
                        app.launch_instance(inst);
                    }
                });
            }
        });
    });

    ui.add_space(10.0);

    segmented_tabs(
        ui,
        &mut app.instance_sub_tab,
        &[
            (InstanceSubTab::Mods, "Mods"),
            (InstanceSubTab::ResourcePacks, "Resource Packs"),
            (InstanceSubTab::ShaderPacks, "Shader Packs"),
            (InstanceSubTab::Browse, "Browse"),
            (InstanceSubTab::Console, "Console"),
        ],
    );
    ui.add_space(10.0);

    match app.instance_sub_tab {
        InstanceSubTab::Mods => draw_content_tab(app, ui, inst, ContentType::Mod),
        InstanceSubTab::ResourcePacks => {
            draw_content_tab(app, ui, inst, ContentType::ResourcePack);
        }
        InstanceSubTab::ShaderPacks => {
            draw_content_tab(app, ui, inst, ContentType::ShaderPack);
        }
        InstanceSubTab::Browse => {
            let expected_key = format!("{}:{:?}", inst.id, app.browse_content_type);
            if (app.browse_content_type != ContentType::Mod || inst.loader != LoaderType::Vanilla)
                && app.mod_browse_loaded_for.as_deref() != Some(expected_key.as_str())
                && !app.mod_search_loading
            {
                app.search_modrinth(inst);
            }
            draw_browse_tab(app, ui, inst);
        }
        InstanceSubTab::Console => draw_console_tab(app, ui),
    }
}

fn draw_console_tab(app: &mut OxideApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        if icon_button(ui, UiIcon::Trash, "Clear Console").clicked() {
            app.game_logs.clear();
        }
    });
    ui.add_space(6.0);

    egui::Frame::new()
        .fill(MUTED)
        .corner_radius(8)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(ui.available_height() - 10.0);
            ScrollArea::vertical()
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    for line in &app.game_logs {
                        let color = if line.starts_with("[ERR]") {
                            DESTRUCTIVE
                        } else {
                            FG
                        };
                        ui.label(RichText::new(line).monospace().size(11.5).color(color));
                    }
                });
        });
}

pub fn build_unified_version_options(
    mc_versions: &[McVersionEntry],
    show_snapshots: bool,
    include_vanilla: bool,
    filter: &str,
) -> Vec<(String, LoaderType, String)> {
    let f = filter.trim().to_lowercase();
    let mut out = Vec::new();

    for v in mc_versions {
        if !show_snapshots && v.kind != "release" {
            continue;
        }
        let mut loaders = Vec::new();
        if include_vanilla {
            loaders.push(LoaderType::Vanilla);
        }
        for loader in [
            LoaderType::Fabric,
            LoaderType::Forge,
            LoaderType::NeoForge,
            LoaderType::Quilt,
        ] {
            if supports_loader(&v.id, loader) {
                loaders.push(loader);
            }
        }

        for loader in loaders {
            let label = format!("{} · {}", v.id, loader.display_name());
            if f.is_empty() || label.to_lowercase().contains(&f) {
                out.push((v.id.clone(), loader, label));
            }
        }
    }
    out
}

fn parse_mc_semver(mc_version: &str) -> (u32, u32, u32) {
    let mut nums = mc_version.split('.').map(|s| {
        let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
        digits.parse::<u32>().unwrap_or(0)
    });
    let major = nums.next().unwrap_or(0);
    let minor = nums.next().unwrap_or(0);
    let patch = nums.next().unwrap_or(0);
    (major, minor, patch)
}

fn supports_loader(mc_version: &str, loader: LoaderType) -> bool {
    if loader == LoaderType::Vanilla {
        return true;
    }
    let (major, minor, patch) = parse_mc_semver(mc_version);
    if major >= 2 {
        // Mojang 2026+ year-based versions (e.g. 26.1, 26.4.1)
        return true;
    }
    if major == 1 {
        return match loader {
            LoaderType::Vanilla => true,
            LoaderType::Fabric | LoaderType::Quilt => minor >= 14,
            LoaderType::Forge => true,
            LoaderType::NeoForge => minor >= 21 || (minor == 20 && patch >= 2),
        };
    }
    // Snapshots (e.g. 24w14a)
    true
}

pub fn draw_create_instance_modal(app: &mut OxideApp, ctx: &egui::Context) {
    let (t, y_offset) = modal_backdrop_and_offset(ctx, "add_version", app.create_modal.open);
    if !app.create_modal.open {
        return;
    }

    let mut open = true;
    egui::Window::new("Add Version")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, y_offset))
        .order(egui::Order::Foreground)
        .default_width(380.0)
        .show(ctx, |ui| {
            ui.multiply_opacity(t);
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut app.create_modal.version_filter)
                        .desired_width(240.0)
                        .hint_text("Search e.g. 1.21.4 fabric..."),
                );
                ui.checkbox(&mut app.create_modal.show_snapshots, "Snapshots");
            });

            ui.add_space(8.0);
            let options = build_unified_version_options(
                &app.mc_versions,
                app.create_modal.show_snapshots,
                true,
                &app.create_modal.version_filter,
            );

            let selected_label = format!(
                "{} · {}",
                app.create_modal.mc_version,
                app.create_modal.loader.display_name()
            );

            let mut selection_changed = false;
            ui.horizontal(|ui| {
                draw_loader_icon(ui, app.create_modal.loader, 22.0);
                egui::ComboBox::from_id_salt("unified_version_combo")
                    .selected_text(selected_label)
                    .width(ui.available_width())
                    .height(320.0)
                    .show_ui(ui, |ui| {
                        for (mc_ver, loader, label) in &options {
                            let is_selected = app.create_modal.mc_version == *mc_ver
                                && app.create_modal.loader == *loader;
                            if ui.selectable_label(is_selected, label).clicked() && !is_selected {
                                app.create_modal.mc_version = mc_ver.clone();
                                app.create_modal.loader = *loader;
                                selection_changed = true;
                            }
                        }
                    });
            });

            if selection_changed {
                app.fetch_loader_versions_for_create();
            }

            if app.create_modal.loader != LoaderType::Vanilla {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if app.create_modal.loading_versions {
                        ui.spinner();
                        ui.label(
                            RichText::new("Resolving latest loader...")
                                .size(12.0)
                                .color(MUTED_FG),
                        );
                    } else if let Some(lv) = &app.create_modal.loader_version {
                        ui.label(
                            RichText::new(format!("Loader: {}", lv))
                                .size(12.0)
                                .color(MUTED_FG),
                        );
                    } else if let Some(err) = &app.create_modal.error {
                        ui.label(RichText::new(err).size(12.0).color(DESTRUCTIVE));
                    }
                });
            }

            ui.add_space(12.0);
            let can_create = !app.create_modal.mc_version.is_empty()
                && !app.create_modal.loading_versions
                && (app.create_modal.loader == LoaderType::Vanilla
                    || app.create_modal.loader_version.is_some());

            ui.add_enabled_ui(can_create, |ui| {
                if ui.add(primary_button("Add")).clicked() {
                    app.submit_create_instance();
                }
            });
        });

    if !open {
        app.create_modal.open = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_ver(id: &str, kind: &str) -> McVersionEntry {
        McVersionEntry {
            id: id.into(),
            kind: kind.into(),
            url: String::new(),
            release_time: None,
        }
    }

    #[test]
    fn test_all_releases_shown_past_snapshots() {
        let mut versions = Vec::new();
        for i in 0..150 {
            versions.push(mk_ver(&format!("26w{:02}a", i), "snapshot"));
        }
        versions.push(mk_ver("26.4.1", "release"));
        versions.push(mk_ver("1.20.4", "release"));
        versions.push(mk_ver("1.16.5", "release"));
        versions.push(mk_ver("1.12.2", "release"));
        versions.push(mk_ver("1.7.10", "release"));

        let opts = build_unified_version_options(&versions, false, true, "");
        let labels: Vec<&str> = opts.iter().map(|(_, _, l)| l.as_str()).collect();

        assert!(labels.contains(&"26.4.1 · NeoForge"));
        assert!(labels.contains(&"1.20.4 · Fabric"));
        assert!(labels.contains(&"1.16.5 · Fabric"));
        assert!(!labels.contains(&"1.16.5 · NeoForge"));
        assert!(labels.contains(&"1.12.2 · Forge"));
        assert!(labels.contains(&"1.7.10 · Vanilla"));
        assert!(labels.contains(&"1.7.10 · Forge"));
        assert!(!labels.contains(&"1.7.10 · Fabric"));
    }
}
