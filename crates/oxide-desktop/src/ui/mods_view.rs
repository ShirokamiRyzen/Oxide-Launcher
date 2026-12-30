use crate::app::{ConfirmAction, InstalledModStatus, InstanceSubTab, ModDetailTab, OxideApp};
use crate::models::{
    ContentType, InstalledMod, Instance, LoaderType, ModrinthCategory, ModrinthProjectDetail,
    ModrinthSort, ModrinthVersion,
};
use crate::mods::toggle_mod_enabled;
use crate::ui::icons::{UiIcon, draw_mod_icon, paint_ui_icon};
use crate::ui::instances::build_unified_version_options;
use crate::ui::{
    BODY_FG, BORDER, DESTRUCTIVE, FG, MUTED, MUTED_FG, SUCCESS, WIN_ACCENT, accent_icon_button,
    badge, card_frame, destructive_icon_button, icon_button, installed_icon_badge,
    installed_pill, modal_backdrop_and_offset, outline_button, primary_button, primary_icon_button,
    secondary_button, segmented_tabs, update_icon_button,
};
use egui::{
    Color32, ColorImage, FontId, RichText, ScrollArea, Stroke, TextFormat, TextureHandle,
    TextureOptions, text::LayoutJob,
};

pub fn draw_content_tab(
    app: &mut OxideApp,
    ui: &mut egui::Ui,
    instance: &Instance,
    kind: ContentType,
) {
    if kind == ContentType::Mod && instance.loader == LoaderType::Vanilla {
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Vanilla instances do not support mods. Create a Fabric, Forge, NeoForge, or Quilt instance to use mods.")
                    .color(MUTED_FG),
            );
        });
        return;
    }

    let items = app.installed_list(kind).to_vec();
    let can_check_updates = kind != ContentType::Mod || instance.loader != LoaderType::Vanilla;

    ui.horizontal_wrapped(|ui| {
        if icon_button(ui, UiIcon::Refresh, "Refresh").clicked() {
            app.scan_instance_content(&instance.id, kind);
        }
        if can_check_updates && !items.is_empty() && ui.add(secondary_button("Check Updates")).clicked() {
            app.check_instance_content_updates(instance, kind);
        }
        if kind == ContentType::Mod && instance.loader != LoaderType::Vanilla {
            let fps_busy = app.installing_keys.contains("fps_pack");
            ui.add_enabled_ui(!fps_busy, |ui| {
                if ui
                    .add(outline_button(if fps_busy {
                        "Installing FPS Pack..."
                    } else {
                        "Install FPS Pack"
                    }))
                    .clicked()
                {
                    app.install_fps_pack_for_instance(instance);
                }
            });
            if fps_busy {
                ui.spinner();
            }
        }
        if ui.add(outline_button(&format!("+ Browse {}", kind.label()))).clicked() {
            app.browse_content_type = kind;
            app.mod_search_results.clear();
            app.mod_browse_loaded_for = None;
            app.mod_search_page = 0;
            app.selected_mod_detail = None;
            app.mod_detail_history.clear();
            app.instance_sub_tab = InstanceSubTab::Browse;
        }

        let updatable_count = items.iter().filter(|m| m.update_available.is_some()).count();
        if updatable_count > 0
            && ui
                .add(primary_button(&format!("Update All ({})", updatable_count)))
                .clicked()
        {
            app.update_all_content(instance, kind);
        }

        if icon_button(ui, UiIcon::Folder, "Open Folder").clicked() {
            let dir = app.config.instance_content_dir(&instance.id, kind);
            let _ = std::fs::create_dir_all(&dir);
            let _ = open::that(dir);
        }
    });

    ui.add_space(8.0);

    if items.is_empty() {
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(format!(
                    "No {} installed. Use the Browse tab to add {} from Modrinth.",
                    kind.label().to_lowercase(),
                    kind.label().to_lowercase()
                ))
                .color(MUTED_FG),
            );
        });
        return;
    }

    let mut need_rescan = false;
    let mut single_update = None;

    ScrollArea::vertical().show(ui, |ui| {
        for m in &items {
            card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let mut enabled = m.enabled;
                    if ui.checkbox(&mut enabled, "").changed() {
                        let _ = toggle_mod_enabled(m);
                        need_rescan = true;
                    }

                    ui.vertical(|ui| {
                        ui.set_max_width((ui.available_width() - 210.0).max(160.0));
                        let title_color = if m.enabled { FG } else { MUTED_FG };
                        ui.label(RichText::new(&m.name).strong().color(title_color));
                        ui.add(
                            egui::Label::new(
                                RichText::new(&m.filename).size(11.5).color(MUTED_FG),
                            )
                            .truncate(),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if destructive_icon_button(ui, UiIcon::Trash, "Remove").clicked() {
                            app.confirm_action = Some(ConfirmAction::RemoveMod {
                                instance_id: instance.id.clone(),
                                content_type: kind,
                                mod_item: m.clone(),
                            });
                        }
                        if let Some(upd) = &m.update_available
                            && ui
                                .add(secondary_button(&format!(
                                    "Update -> {}",
                                    upd.version_number
                                )))
                                .clicked()
                        {
                            single_update = Some((m.clone(), upd.clone()));
                        }
                    });
                });
            });
            ui.add_space(4.0);
        }
    });

    if need_rescan {
        app.scan_instance_content(&instance.id, kind);
    }
    if let Some((old_mod, new_ver)) = single_update {
        app.update_single_content(instance, kind, old_mod, new_ver);
    }
}

pub fn draw_browse_tab(app: &mut OxideApp, ui: &mut egui::Ui, instance: &Instance) {
    if app.mod_detail_loading {
        ui.horizontal(|ui| {
            if icon_button(ui, UiIcon::ArrowLeft, "Back").clicked() {
                app.mod_detail_loading = false;
                app.clear_mod_media();
                if let Some(prev) = app.mod_detail_history.pop() {
                    app.selected_mod_detail = Some(prev);
                } else {
                    app.selected_mod_detail = None;
                }
            }
            ui.spinner();
            ui.label(RichText::new("Loading details...").color(MUTED_FG));
        });
        return;
    }

    if let Some((detail, versions)) = app.selected_mod_detail.clone() {
        draw_mod_detail_view(app, ui, instance, &detail, &versions);
        return;
    }

    let prev_kind = app.browse_content_type;
    let mut trigger_search = false;
    ui.horizontal(|ui| {
        if segmented_tabs(
            ui,
            &mut app.browse_content_type,
            &[
                (ContentType::Mod, "Mods"),
                (ContentType::ResourcePack, "Resource Packs"),
                (ContentType::ShaderPack, "Shader Packs"),
            ],
        ) && app.browse_content_type != prev_kind
        {
            app.mod_search_page = 0;
            app.mod_search_results.clear();
            app.mod_browse_loaded_for = None;
            app.mod_detail_history.clear();
            trigger_search = true;
        }
    });
    ui.add_space(8.0);

    let kind = app.browse_content_type;
    if kind == ContentType::Mod && instance.loader == LoaderType::Vanilla {
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Vanilla instances do not support mods. Switch to Resource Packs or Shader Packs above, or create a Fabric/Forge/NeoForge instance.")
                    .color(MUTED_FG),
            );
        });
        return;
    }

    // Toolbar: Search + Sort + Category (mods only)
    ui.horizontal(|ui| {
        let spacing = ui.spacing().item_spacing.x;
        let search_btn_w = 80.0;
        let sort_w = 150.0;
        let cat_w = if kind == ContentType::Mod { 140.0 } else { 0.0 };
        let spinner_w = if app.mod_search_loading { 26.0 } else { 0.0 };
        let gaps = if kind == ContentType::Mod {
            spacing * 3.0
        } else {
            spacing * 2.0
        } + if app.mod_search_loading { spacing } else { 0.0 };
        let search_w =
            (ui.available_width() - search_btn_w - sort_w - cat_w - spinner_w - gaps - 8.0)
                .max(180.0);

        let resp = ui.add(
            egui::TextEdit::singleline(&mut app.mod_search_query)
                .desired_width(search_w)
                .min_size(egui::vec2(search_w, 30.0))
                .margin(egui::Margin::symmetric(10, 6))
                .vertical_align(egui::Align::Center)
                .hint_text(format!("Search {} on Modrinth...", kind.label())),
        );
        let enter_pressed = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if ui
            .add(primary_button("Search").min_size(egui::vec2(search_btn_w, 30.0)))
            .clicked()
            || enter_pressed
        {
            app.mod_search_page = 0;
            trigger_search = true;
        }

        egui::ComboBox::from_id_salt("mod_sort_combo")
            .selected_text(app.mod_search_sort.label())
            .width(sort_w)
            .show_ui(ui, |ui| {
                for sort in ModrinthSort::ALL {
                    if ui
                        .selectable_value(&mut app.mod_search_sort, sort, sort.label())
                        .changed()
                    {
                        app.mod_search_page = 0;
                        trigger_search = true;
                    }
                }
            });

        if kind == ContentType::Mod {
            egui::ComboBox::from_id_salt("mod_cat_combo")
                .selected_text(app.mod_search_category.label())
                .width(cat_w)
                .show_ui(ui, |ui| {
                    for cat in ModrinthCategory::ALL {
                        if ui
                            .selectable_value(&mut app.mod_search_category, cat, cat.label())
                            .changed()
                        {
                            app.mod_search_page = 0;
                            trigger_search = true;
                        }
                    }
                });
        }

        if app.mod_search_loading {
            ui.spinner();
        }
    });

    ui.add_space(8.0);

    let mut install_pid: Option<String> = None;
    let mut update_pair: Option<(InstalledMod, ModrinthVersion)> = None;
    let mut open_detail_pid: Option<String> = None;

    let total_pages = (app.mod_search_total.max(1) as f64 / 20.0).ceil() as u32;

    ScrollArea::vertical()
        .max_height(ui.available_height() - 40.0)
        .show(ui, |ui| {
            if app.mod_search_results.is_empty() && !app.mod_search_loading {
                card_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new(format!(
                            "No compatible mods found for {} {} matching your filter.",
                            instance.mc_version,
                            instance.loader.display_name()
                        ))
                        .color(MUTED_FG),
                    );
                });
            }

            for hit in &app.mod_search_results {
                let icon_bytes = app.mod_icons.get(&hit.project_id).map(|v| v.as_slice());
                card_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        draw_mod_icon(ui, &hit.project_id, icon_bytes, 40.0);
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            ui.set_max_width((ui.available_width() - 180.0).max(160.0));
                            ui.horizontal_wrapped(|ui| {
                                let title_resp = ui.add(
                                    egui::Label::new(
                                        RichText::new(&hit.title).strong().size(14.0).color(FG),
                                    )
                                    .sense(egui::Sense::click()),
                                );
                                if title_resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if title_resp.clicked() {
                                    open_detail_pid = Some(hit.project_id.clone());
                                }
                                if !hit.author.is_empty() {
                                    ui.label(
                                        RichText::new(format!("by {}", hit.author))
                                            .size(11.5)
                                            .color(MUTED_FG),
                                    );
                                }
                                badge(ui, &format!("{} dl", format_downloads(hit.downloads)));
                                for cat in hit.categories.iter().take(2) {
                                    badge(ui, cat);
                                }
                            });
                            ui.label(
                                RichText::new(&hit.description)
                                    .size(12.0)
                                    .color(MUTED_FG),
                            );
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let is_installing = app.installing_keys.contains(&hit.project_id);
                            if is_installing {
                                ui.spinner();
                                ui.label(RichText::new("Installing...").size(12.0).color(MUTED_FG));
                            } else {
                                match app.installed_status_for_project(kind, &hit.project_id) {
                                    InstalledModStatus::NotInstalled => {
                                        if icon_button(ui, UiIcon::Download, "Install").clicked() {
                                            install_pid = Some(hit.project_id.clone());
                                        }
                                    }
                                    InstalledModStatus::UpToDate => {
                                        installed_icon_badge(ui, "Installed (Up to date)");
                                    }
                                    InstalledModStatus::UpdateAvailable { installed, latest } => {
                                        let tip = format!("Update to {}", latest.version_number);
                                        if update_icon_button(ui, &tip).clicked() {
                                            update_pair = Some((installed, latest));
                                        }
                                    }
                                }
                            }
                            if icon_button(ui, UiIcon::Book, "View Details").clicked() {
                                open_detail_pid = Some(hit.project_id.clone());
                            }
                        });
                    });
                });
                ui.add_space(6.0);
            }
        });

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let can_prev = app.mod_search_page > 0 && !app.mod_search_loading;
        let can_next =
            app.mod_search_page + 1 < total_pages && !app.mod_search_loading;
        ui.add_enabled_ui(can_prev, |ui| {
            if icon_button(ui, UiIcon::ChevronLeft, "Previous Page").clicked() {
                app.mod_search_page -= 1;
                trigger_search = true;
            }
        });
        ui.label(
            RichText::new(format!(
                "Page {} / {} ({} {})",
                app.mod_search_page + 1,
                total_pages.max(1),
                app.mod_search_total,
                kind.label().to_lowercase()
            ))
            .size(12.0)
            .color(MUTED_FG),
        );
        ui.add_enabled_ui(can_next, |ui| {
            if icon_button(ui, UiIcon::ChevronRight, "Next Page").clicked() {
                app.mod_search_page += 1;
                trigger_search = true;
            }
        });
    });

    if trigger_search {
        app.search_modrinth(instance);
    }
    if let Some(pid) = open_detail_pid {
        app.open_mod_detail(instance, pid);
    }
    if let Some(pid) = install_pid {
        app.install_modrinth_mod(instance, kind, pid);
    }
    if let Some((old_mod, new_ver)) = update_pair {
        app.update_single_content(instance, kind, old_mod, new_ver);
    }
}

fn draw_mod_detail_view(
    app: &mut OxideApp,
    ui: &mut egui::Ui,
    instance: &Instance,
    detail: &ModrinthProjectDetail,
    versions: &[ModrinthVersion],
) {
    let kind = app.browse_content_type;
    let mut go_back = false;
    let mut install_latest: Option<ModrinthVersion> = None;
    let mut update_latest: Option<(InstalledMod, ModrinthVersion)> = None;

    // Row 1: Back icon + primary actions
    let back_tip = if app.mod_detail_history.is_empty() {
        "Back to Browse"
    } else {
        "Back to previous mod"
    };
    ui.horizontal(|ui| {
        if icon_button(ui, UiIcon::ArrowLeft, back_tip).clicked() {
            go_back = true;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let status = app.installed_status_for_detail(kind, &detail.id, versions);
            match status {
                InstalledModStatus::NotInstalled => {
                    if let Some(latest) = versions.first().cloned() {
                        let busy = app.installing_keys.contains(&latest.id);
                        if busy {
                            ui.spinner();
                            ui.label(RichText::new("Installing...").size(12.0).color(MUTED_FG));
                        } else if primary_icon_button(ui, UiIcon::Download, "Install Latest").clicked() {
                            install_latest = Some(latest);
                        }
                    }
                }
                InstalledModStatus::UpToDate => {
                    installed_pill(ui, "Installed");
                }
                InstalledModStatus::UpdateAvailable { installed, latest } => {
                    let busy = app.installing_keys.contains(&latest.id);
                    if busy {
                        ui.spinner();
                        ui.label(RichText::new("Updating...").size(12.0).color(MUTED_FG));
                    } else if accent_icon_button(
                        ui,
                        UiIcon::Update,
                        &format!("Update ({})", latest.version_number),
                    )
                    .clicked()
                    {
                        update_latest = Some((installed, latest));
                    }
                }
            }
            if icon_button(ui, UiIcon::ExternalLink, "Open on Modrinth").clicked() {
                let _ = open::that(format!(
                    "https://modrinth.com/{}/{}",
                    kind.project_type(),
                    detail.slug
                ));
            }
        });
    });

    if go_back {
        app.clear_mod_media();
        if let Some(prev) = app.mod_detail_history.pop() {
            app.selected_mod_detail = Some(prev);
        } else {
            app.selected_mod_detail = None;
        }
        return;
    }
    if let Some(latest) = install_latest {
        app.install_modrinth_version(instance, kind, latest);
    }
    if let Some((old_mod, new_ver)) = update_latest {
        app.update_single_content(instance, kind, old_mod, new_ver);
    }

    ui.add_space(10.0);

    // Row 2: Mod identity & full-width wrapping description
    ui.horizontal(|ui| {
        let icon_bytes = app.mod_icons.get(&detail.id).map(|v| v.as_slice());
        draw_mod_icon(ui, &detail.id, icon_bytes, 48.0);
        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.set_max_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.heading(RichText::new(&detail.title).size(18.0).strong().color(FG));
                badge(ui, &format!("{} dl", format_downloads(detail.downloads)));
                badge(ui, &format!("{} followers", format_downloads(detail.followers)));
                if let Some(lic) = &detail.license {
                    badge(ui, &lic.id);
                }
            });
            ui.add_space(2.0);
            ui.label(
                RichText::new(&detail.description)
                    .size(12.5)
                    .color(MUTED_FG),
            );
        });
    });

    ui.add_space(10.0);
    ui.horizontal(|ui| {
        segmented_tabs(
            ui,
            &mut app.mod_detail_tab,
            &[
                (ModDetailTab::Overview, "Overview"),
                (ModDetailTab::Versions, "Versions"),
            ],
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(url) = &detail.source_url
                && !url.is_empty()
                && icon_button(ui, UiIcon::Code, "Source Code").clicked()
            {
                let _ = open::that(url);
            }
            if let Some(url) = &detail.wiki_url
                && !url.is_empty()
                && icon_button(ui, UiIcon::Book, "Wiki").clicked()
            {
                let _ = open::that(url);
            }
            if let Some(url) = &detail.issues_url
                && !url.is_empty()
                && icon_button(ui, UiIcon::Bug, "Issues").clicked()
            {
                let _ = open::that(url);
            }
        });
    });
    ui.add_space(8.0);

    match app.mod_detail_tab {
        ModDetailTab::Overview => {
            let mut open_modrinth_target: Option<(Option<ContentType>, String)> = None;
            card_frame()
                .inner_margin(egui::Margin::same(16))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ScrollArea::vertical()
                        .id_salt("mod_overview_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if !detail.categories.is_empty() {
                                ui.horizontal_wrapped(|ui| {
                                    for c in &detail.categories {
                                        badge(ui, c);
                                    }
                                });
                                ui.add_space(8.0);
                            }
                            if let Some(target) = render_mod_markdown(app, ui, &detail.body) {
                                open_modrinth_target = Some(target);
                            }
                            let extra_gallery: Vec<_> = detail
                                .gallery
                                .iter()
                                .filter(|g| !detail.body.contains(&g.url))
                                .collect();
                            if !extra_gallery.is_empty() {
                                ui.add_space(10.0);
                                ui.separator();
                                ui.add_space(6.0);
                                ui.label(RichText::new("Gallery").strong().size(15.0).color(FG));
                                ui.add_space(6.0);
                                for item in extra_gallery {
                                    let alt = item.title.as_deref().unwrap_or("");
                                    draw_mod_media(app, ui, &item.url, alt);
                                    if let Some(title) = item.title.as_deref().filter(|t| !t.is_empty()) {
                                        ui.label(RichText::new(title).size(11.5).color(MUTED_FG));
                                    }
                                    ui.add_space(6.0);
                                }
                            }
                        });
                });
            if let Some((maybe_kind, slug)) = open_modrinth_target {
                if app.mod_detail_history.len() >= 10 {
                    app.mod_detail_history.remove(0);
                }
                app.mod_detail_history
                    .push((detail.clone(), versions.to_vec()));
                if let Some(k) = maybe_kind {
                    app.browse_content_type = k;
                }
                app.open_mod_detail(instance, slug);
            }
        }
        ModDetailTab::Versions => {
            if versions.is_empty() {
                card_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new(format!(
                            "No compatible versions for {} · {}.",
                            instance.mc_version,
                            instance.loader.display_name()
                        ))
                        .color(MUTED_FG),
                    );
                });
                return;
            }

            let mut install_ver: Option<ModrinthVersion> = None;
            let installed_for_project = app
                .installed_list(kind)
                .iter()
                .find(|m| {
                    m.project_id.as_deref() == Some(detail.id.as_str())
                        || versions.iter().any(|ver| {
                            ver.files
                                .iter()
                                .any(|f| f.hashes.sha1.eq_ignore_ascii_case(&m.sha1))
                        })
                })
                .cloned();
            ScrollArea::vertical()
                .id_salt("mod_versions_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for v in versions {
                        let is_this_installed = app.installed_list(kind).iter().any(|m| {
                            m.installed_version_id.as_deref() == Some(v.id.as_str())
                                || v.files
                                    .iter()
                                    .any(|f| f.hashes.sha1.eq_ignore_ascii_case(&m.sha1))
                        });
                        card_frame().show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.set_max_width((ui.available_width() - 120.0).max(160.0));
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(
                                            RichText::new(&v.name)
                                                .strong()
                                                .size(13.5)
                                                .color(FG),
                                        );
                                        badge(ui, &v.version_number);
                                        for l in &v.loaders {
                                            badge(ui, l);
                                        }
                                    });
                                    let mc_summary = if v.game_versions.len() > 6 {
                                        format!(
                                            "{} +{} more",
                                            v.game_versions[..6].join(", "),
                                            v.game_versions.len() - 6
                                        )
                                    } else {
                                        v.game_versions.join(", ")
                                    };
                                    ui.label(
                                        RichText::new(format!("MC: {}", mc_summary))
                                            .size(11.5)
                                            .color(MUTED_FG),
                                    );
                                });

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let busy = app.installing_keys.contains(&v.id);
                                        if busy {
                                            ui.spinner();
                                            ui.label(
                                                RichText::new("Installing...")
                                                    .size(12.0)
                                                    .color(MUTED_FG),
                                            );
                                        } else if is_this_installed {
                                            installed_icon_badge(ui, "Installed");
                                        } else if icon_button(
                                            ui,
                                            UiIcon::Download,
                                            "Install this version",
                                        )
                                        .clicked()
                                        {
                                            install_ver = Some(v.clone());
                                        }
                                    },
                                );
                            });
                        });
                        ui.add_space(6.0);
                    }
                });

            if let Some(ver) = install_ver {
                if let Some(old_mod) = installed_for_project {
                    app.update_single_content(instance, kind, old_mod, ver);
                } else {
                    app.install_modrinth_version(instance, kind, ver);
                }
            }
        }
    }
}

pub fn parse_modrinth_project_url(url: &str) -> Option<(Option<ContentType>, String)> {
    let trimmed = url.trim();
    let without_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))?;
    let host_and_path = without_scheme
        .strip_prefix("www.")
        .unwrap_or(without_scheme);
    let rest = host_and_path.strip_prefix("modrinth.com/")?;
    let mut parts = rest.split('/');
    let kind_seg = parts.next()?;
    let slug_raw = parts.next()?;
    let slug = slug_raw
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .trim();
    if slug.is_empty() {
        return None;
    }
    let kind = match kind_seg {
        "mod" => Some(ContentType::Mod),
        "resourcepack" => Some(ContentType::ResourcePack),
        "shader" => Some(ContentType::ShaderPack),
        "project" | "plugin" | "datapack" | "modpack" => None,
        _ => return None,
    };
    Some((kind, slug.to_string()))
}

fn is_skippable_media_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.ends_with(".svg")
        || lower.contains(".svg?")
        || lower.contains("img.shields.io")
        || lower.contains("badgen.net")
        || lower.contains("badge.fury.io")
}

fn extract_standalone_image(line: &str) -> Option<(&str, &str)> {
    let trimmed = line.trim();
    let after_bang = trimmed.strip_prefix("![")?;
    let mid = after_bang.find("](")?;
    let alt = &after_bang[..mid];
    let after_mid = &after_bang[mid + 2..];
    let close_p = after_mid.find(')')?;
    if close_p + 1 != after_mid.len() {
        return None;
    }
    let url = after_mid[..close_p].trim();
    if url.starts_with("http://") || url.starts_with("https://") {
        Some((alt.trim(), url))
    } else {
        None
    }
}

fn extract_video_link(line: &str) -> Option<(&str, &str)> {
    let trimmed = line.trim();
    if let Some(url) = trimmed
        .strip_prefix("[Video](")
        .and_then(|s| s.strip_suffix(')'))
    {
        return Some(("Open Video in Browser", url.trim()));
    }
    if let Some(url) = trimmed
        .strip_prefix("[Video / Embed](")
        .and_then(|s| s.strip_suffix(')'))
    {
        return Some(("Open Embedded Video in Browser", url.trim()));
    }
    None
}

fn draw_mod_media(
    app: &mut OxideApp,
    ui: &mut egui::Ui,
    url: &str,
    alt: &str,
) -> Option<egui::Response> {
    if is_skippable_media_url(url) || alt.eq_ignore_ascii_case("divider") {
        return None;
    }

    match app.mod_media.get(url) {
        Some(Some(frames)) if !frames.is_empty() => {
            let frame_idx = if frames.len() == 1 {
                0
            } else {
                let total_ms: u64 = frames.iter().map(|f| f.delay_ms.max(40) as u64).sum();
                let now_ms = (ui.ctx().input(|i| i.time) * 1000.0) as u64;
                let pos_ms = if total_ms > 0 { now_ms % total_ms } else { 0 };
                let mut acc = 0u64;
                let mut chosen = 0usize;
                for (idx, f) in frames.iter().enumerate() {
                    acc += f.delay_ms.max(40) as u64;
                    if pos_ms < acc {
                        chosen = idx;
                        break;
                    }
                }
                let delay = frames[chosen].delay_ms.max(40) as u64;
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(delay));
                chosen
            };

            let frame = &frames[frame_idx];
            let tex_key = egui::Id::new(("mod_media_tex", url));
            let existing = ui
                .ctx()
                .data(|d| d.get_temp::<(TextureHandle, usize)>(tex_key));

            let tex = match existing {
                Some((mut handle, last_idx)) => {
                    if last_idx != frame_idx {
                        let img = ColorImage::from_rgba_unmultiplied(
                            [frame.width as usize, frame.height as usize],
                            &frame.rgba,
                        );
                        handle.set(img, TextureOptions::LINEAR);
                        ui.ctx().data_mut(|d| d.insert_temp(tex_key, (handle.clone(), frame_idx)));
                    }
                    handle
                }
                None => {
                    let img = ColorImage::from_rgba_unmultiplied(
                        [frame.width as usize, frame.height as usize],
                        &frame.rgba,
                    );
                    let handle = ui.ctx().load_texture(
                        format!("media_{}", url),
                        img,
                        TextureOptions::LINEAR,
                    );
                    ui.ctx()
                        .data_mut(|d| d.insert_temp(tex_key, (handle.clone(), frame_idx)));
                    handle
                }
            };

            let max_w = ui.available_width().min(620.0).max(160.0);
            let aspect = if frame.height > 0 {
                frame.width as f32 / frame.height as f32
            } else {
                1.0
            };
            let draw_w = (frame.width as f32).min(max_w);
            let draw_h = (draw_w / aspect).min(380.0);
            let resp = ui.add(
                egui::Image::new(&tex)
                    .fit_to_exact_size(egui::vec2(draw_w, draw_h))
                    .corner_radius(6.0)
                    .sense(egui::Sense::click()),
            );
            ui.add_space(4.0);
            Some(resp)
        }
        Some(Some(_)) | Some(None) => None,
        None => {
            app.request_mod_media(url.to_string());
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Loading media...").size(11.5).color(MUTED_FG));
            });
            None
        }
    }
}

fn pre_normalize_markdown_blocks(input: &str) -> String {
    // Collapse multi-line linked images like:
    // [
    // ![alt](img)
    // ](link)
    // and heading-wrapped images like `# \n![alt](img)` into single-line markdown.
    let lines: Vec<&str> = input.lines().collect();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < lines.len() {
        let cur = lines[i].trim();
        if cur == "["
            && i + 2 < lines.len()
            && extract_standalone_image(lines[i + 1].trim()).is_some()
            && let Some(link_rest) = lines[i + 2].trim().strip_prefix("](")
            && link_rest.ends_with(')')
        {
            out.push('[');
            out.push_str(lines[i + 1].trim());
            out.push_str("](");
            out.push_str(link_rest);
            out.push('\n');
            i += 3;
            continue;
        }
        if (cur == "#" || cur == "##" || cur == "###" || cur == "####")
            && i + 1 < lines.len()
            && extract_standalone_image(lines[i + 1].trim()).is_some()
        {
            out.push_str(lines[i + 1].trim());
            out.push('\n');
            i += 2;
            continue;
        }
        out.push_str(lines[i]);
        out.push('\n');
        i += 1;
    }
    out
}

fn extract_linked_image(line: &str) -> Option<(&str, &str, &str)> {
    let trimmed = line.trim();
    let after_open = trimmed.strip_prefix("[![")?;
    let mid_img = after_open.find("](")?;
    let alt = &after_open[..mid_img];
    let after_img_mid = &after_open[mid_img + 2..];
    let end_img = after_img_mid.find(')')?;
    let img_url = after_img_mid[..end_img].trim();
    let after_img = &after_img_mid[end_img + 1..];
    let after_link_mid = after_img.strip_prefix("](")?;
    let end_link = after_link_mid.find(')')?;
    if end_link + 1 != after_link_mid.len() {
        return None;
    }
    let link_url = after_link_mid[..end_link].trim();
    if (img_url.starts_with("http://") || img_url.starts_with("https://"))
        && (link_url.starts_with("http://") || link_url.starts_with("https://"))
    {
        Some((alt.trim(), img_url, link_url))
    } else {
        None
    }
}

fn strip_heading_prefix(line: &str) -> &str {
    let trimmed = line.trim();
    for pfx in ["#### ", "### ", "## ", "# "] {
        if let Some(rest) = trimmed.strip_prefix(pfx) {
            return rest.trim();
        }
    }
    trimmed
}

fn render_mod_markdown(
    app: &mut OxideApp,
    ui: &mut egui::Ui,
    body: &str,
) -> Option<(Option<ContentType>, String)> {
    let mut clicked_modrinth: Option<(Option<ContentType>, String)> = None;
    let normalized = pre_normalize_markdown_blocks(&normalize_html_to_markdown(body));
    let mut in_code_block = false;
    let mut code_buf = String::new();
    let mut prev_blank = false;

    for line in normalized.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            if !in_code_block && trimmed.len() >= 6 && trimmed[3..].ends_with("```") {
                let inline_code = trimmed[3..trimmed.len() - 3].trim();
                if !inline_code.is_empty() {
                    egui::Frame::new()
                        .fill(MUTED)
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .corner_radius(6)
                        .show(ui, |ui| {
                            ui.label(RichText::new(inline_code).monospace().size(12.0).color(FG));
                        });
                    ui.add_space(4.0);
                }
                prev_blank = false;
                continue;
            }
            if in_code_block {
                let block = code_buf.trim_end().to_string();
                code_buf.clear();
                if !block.is_empty() {
                    egui::Frame::new()
                        .fill(MUTED)
                        .inner_margin(egui::Margin::symmetric(10, 8))
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .corner_radius(6)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new(block).monospace().size(12.0).color(FG));
                        });
                    ui.add_space(4.0);
                }
                in_code_block = false;
            } else {
                in_code_block = true;
            }
            prev_blank = false;
            continue;
        }
        if in_code_block {
            code_buf.push_str(line);
            code_buf.push('\n');
            continue;
        }

        if let Some((alt, img_url, link_url)) = extract_linked_image(trimmed)
            && !is_skippable_media_url(img_url)
        {
            if let Some(resp) = draw_mod_media(app, ui, img_url, alt) {
                let resp = resp
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(link_url);
                if resp.clicked() {
                    if let Some(target) = parse_modrinth_project_url(link_url) {
                        clicked_modrinth = Some(target);
                    } else {
                        let _ = open::that(link_url);
                    }
                }
            }
            prev_blank = false;
            continue;
        }

        let maybe_heading_img = strip_heading_prefix(trimmed);
        if let Some((alt, img_url)) = extract_standalone_image(maybe_heading_img) {
            draw_mod_media(app, ui, img_url, alt);
            prev_blank = false;
            continue;
        }

        if let Some((label, video_url)) = extract_video_link(trimmed) {
            let resp = egui::Frame::new()
                .fill(MUTED)
                .inner_margin(egui::Margin::symmetric(10, 7))
                .stroke(Stroke::new(1.0_f32, BORDER))
                .corner_radius(6)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (icon_rect, _) =
                            ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                        paint_ui_icon(ui.painter(), icon_rect, UiIcon::Video, WIN_ACCENT);
                        ui.label(RichText::new(label).size(12.5).color(WIN_ACCENT));
                    });
                })
                .response
                .interact(egui::Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.clicked() {
                let _ = open::that(video_url);
            }
            ui.add_space(4.0);
            prev_blank = false;
            continue;
        }

        let cleaned = strip_standalone_markdown_images(trimmed);
        let cleaned = cleaned.trim();
        if cleaned.is_empty() {
            if !prev_blank {
                ui.add_space(5.0);
                prev_blank = true;
            }
            continue;
        }
        prev_blank = false;

        if cleaned == "---" || cleaned == "***" || cleaned == "___" {
            ui.add_space(4.0);
            ui.separator();
            ui.add_space(4.0);
            continue;
        }

        if let Some(h) = cleaned.strip_prefix("#### ") {
            ui.add_space(4.0);
            ui.label(RichText::new(strip_inline_markers(h)).strong().size(13.5).color(FG));
        } else if let Some(h) = cleaned.strip_prefix("### ") {
            ui.add_space(5.0);
            ui.label(RichText::new(strip_inline_markers(h)).strong().size(14.5).color(FG));
        } else if let Some(h) = cleaned.strip_prefix("## ") {
            ui.add_space(7.0);
            ui.label(RichText::new(strip_inline_markers(h)).strong().size(16.0).color(FG));
        } else if let Some(h) = cleaned.strip_prefix("# ") {
            ui.add_space(9.0);
            ui.label(RichText::new(strip_inline_markers(h)).strong().size(18.0).color(FG));
        } else if let Some(q) = cleaned.strip_prefix("> ") {
            egui::Frame::new()
                .fill(MUTED)
                .inner_margin(egui::Margin::symmetric(10, 5))
                .stroke(Stroke::new(1.0_f32, BORDER))
                .corner_radius(4)
                .show(ui, |ui| {
                    if let Some(target) = render_inline_rich_with_nav(ui, q, BODY_FG) {
                        clicked_modrinth = Some(target);
                    }
                });
        } else if let Some(item) = cleaned
            .strip_prefix("- ")
            .or_else(|| cleaned.strip_prefix("* "))
            .or_else(|| cleaned.strip_prefix("+ "))
        {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("•").size(12.5).color(WIN_ACCENT));
                if let Some(target) = render_inline_rich_with_nav(ui, item, BODY_FG) {
                    clicked_modrinth = Some(target);
                }
            });
        } else if let Some(target) = render_inline_rich_with_nav(ui, cleaned, BODY_FG) {
            clicked_modrinth = Some(target);
        }
    }

    if in_code_block && !code_buf.trim().is_empty() {
        egui::Frame::new()
            .fill(MUTED)
            .inner_margin(egui::Margin::symmetric(10, 8))
            .stroke(Stroke::new(1.0_f32, BORDER))
            .corner_radius(6)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(code_buf.trim_end()).monospace().size(12.0).color(FG));
            });
    }

    clicked_modrinth
}

pub fn render_clean_markdown(ui: &mut egui::Ui, body: &str) {
    let normalized = normalize_html_to_markdown(body);
    let mut in_code_block = false;
    let mut code_buf = String::new();
    let mut prev_blank = false;

    for line in normalized.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            if in_code_block {
                let block = code_buf.trim_end().to_string();
                code_buf.clear();
                if !block.is_empty() {
                    egui::Frame::new()
                        .fill(MUTED)
                        .inner_margin(egui::Margin::symmetric(10, 8))
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .corner_radius(6)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new(block).monospace().size(12.0).color(FG));
                        });
                    ui.add_space(4.0);
                }
                in_code_block = false;
            } else {
                in_code_block = true;
            }
            prev_blank = false;
            continue;
        }
        if in_code_block {
            code_buf.push_str(line);
            code_buf.push('\n');
            continue;
        }

        let cleaned = strip_standalone_markdown_images(trimmed);
        let cleaned = cleaned.trim();
        if cleaned.is_empty() {
            if !prev_blank {
                ui.add_space(5.0);
                prev_blank = true;
            }
            continue;
        }
        prev_blank = false;

        if cleaned == "---" || cleaned == "***" || cleaned == "___" {
            ui.add_space(4.0);
            ui.separator();
            ui.add_space(4.0);
            continue;
        }

        if let Some(h) = cleaned.strip_prefix("#### ") {
            ui.add_space(4.0);
            ui.label(RichText::new(strip_inline_markers(h)).strong().size(13.5).color(FG));
        } else if let Some(h) = cleaned.strip_prefix("### ") {
            ui.add_space(5.0);
            ui.label(RichText::new(strip_inline_markers(h)).strong().size(14.5).color(FG));
        } else if let Some(h) = cleaned.strip_prefix("## ") {
            ui.add_space(7.0);
            ui.label(RichText::new(strip_inline_markers(h)).strong().size(16.0).color(FG));
        } else if let Some(h) = cleaned.strip_prefix("# ") {
            ui.add_space(9.0);
            ui.label(RichText::new(strip_inline_markers(h)).strong().size(18.0).color(FG));
        } else if let Some(q) = cleaned.strip_prefix("> ") {
            egui::Frame::new()
                .fill(MUTED)
                .inner_margin(egui::Margin::symmetric(10, 5))
                .stroke(Stroke::new(1.0_f32, BORDER))
                .corner_radius(4)
                .show(ui, |ui| {
                    render_inline_rich(ui, q, BODY_FG);
                });
        } else if let Some(item) = cleaned
            .strip_prefix("- ")
            .or_else(|| cleaned.strip_prefix("* "))
            .or_else(|| cleaned.strip_prefix("+ "))
        {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("•").size(12.5).color(WIN_ACCENT));
                render_inline_rich(ui, item, BODY_FG);
            });
        } else {
            render_inline_rich(ui, cleaned, BODY_FG);
        }
    }

    if in_code_block && !code_buf.trim().is_empty() {
        egui::Frame::new()
            .fill(MUTED)
            .inner_margin(egui::Margin::symmetric(10, 8))
            .stroke(Stroke::new(1.0_f32, BORDER))
            .corner_radius(6)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(code_buf.trim_end()).monospace().size(12.0).color(FG));
            });
    }
}

fn strip_standalone_markdown_images(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;

    while let Some(pos) = rest.find("![") {
        out.push_str(&rest[..pos]);
        let after_bang = &rest[pos + 1..]; // starts with '['
        if let Some(mid) = after_bang.find("](") {
            let after_mid = &after_bang[mid + 2..];
            if let Some(close_p) = after_mid.find(')') {
                rest = &after_mid[close_p + 1..];
                continue;
            }
        }
        out.push_str("![");
        rest = &rest[pos + 2..];
    }
    out.push_str(rest);
    out
}

fn strip_inline_markers(s: &str) -> String {
    s.replace("**", "").replace("__", "").replace('`', "")
}

fn render_inline_rich(ui: &mut egui::Ui, line: &str, base_color: Color32) {
    if let Some(url) = render_inline_rich_inner(ui, line, base_color) {
        let _ = open::that(url);
    }
}

fn render_inline_rich_with_nav(
    ui: &mut egui::Ui,
    line: &str,
    base_color: Color32,
) -> Option<(Option<ContentType>, String)> {
    if let Some(url) = render_inline_rich_inner(ui, line, base_color) {
        if let Some(target) = parse_modrinth_project_url(&url) {
            return Some(target);
        }
        let _ = open::that(url);
    }
    None
}

fn render_inline_rich_inner(ui: &mut egui::Ui, line: &str, base_color: Color32) -> Option<String> {
    // Convert nested image-links `[![alt](img)](url)` -> `[alt](url)` before parsing links
    let normalized_links = simplify_nested_image_links(line);
    let line_ref = normalized_links.as_str();
    let mut clicked_url: Option<String> = None;

    if line_ref.contains("](") {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            let mut rest = line_ref;
            while let Some(open_b) = rest.find('[') {
                let is_img = open_b > 0 && rest.as_bytes()[open_b - 1] == b'!';
                if let Some(mid) = rest[open_b..].find("](")
                    && let Some(close_p) = rest[open_b + mid + 2..].find(')')
                {
                    let prefix_end = if is_img { open_b - 1 } else { open_b };
                    let prefix = &rest[..prefix_end];
                    if !prefix.is_empty() {
                        ui.label(layout_inline_job(prefix, base_color));
                    }
                    let label = &rest[open_b + 1..open_b + mid];
                    let url = &rest[open_b + mid + 2..open_b + mid + 2 + close_p];
                    if !is_img && !label.is_empty() {
                        if ui
                            .link(
                                RichText::new(strip_inline_markers(label))
                                    .size(12.5)
                                    .color(WIN_ACCENT),
                            )
                            .clicked()
                        {
                            clicked_url = Some(url.to_string());
                        }
                    }
                    rest = &rest[open_b + mid + 2 + close_p + 1..];
                    continue;
                }
                break;
            }
            if !rest.is_empty() {
                ui.label(layout_inline_job(rest, base_color));
            }
        });
    } else {
        ui.label(layout_inline_job(line_ref, base_color));
    }
    clicked_url
}

fn simplify_nested_image_links(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(start) = rest.find("[![") {
        out.push_str(&rest[..start]);
        let inner = &rest[start + 2..]; // starts with '[' of inner ![alt](img)
        if let Some(inner_mid) = inner.find("](")
            && let Some(inner_end) = inner[inner_mid + 2..].find(')')
        {
            let alt = inner[1..inner_mid].trim();
            let after_img = &inner[inner_mid + 2 + inner_end + 1..];
            if let Some(after_outer_mid) = after_img.strip_prefix("](")
                && let Some(outer_end) = after_outer_mid.find(')')
            {
                let url = after_outer_mid[..outer_end].trim();
                let label = if alt.is_empty() { "Link" } else { alt };
                out.push('[');
                out.push_str(label);
                out.push_str("](");
                out.push_str(url);
                out.push(')');
                rest = &after_outer_mid[outer_end + 1..];
                continue;
            }
        }
        out.push_str("[![");
        rest = &rest[start + 3..];
    }
    out.push_str(rest);
    out
}

fn layout_inline_job(text: &str, base_color: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let normal = TextFormat {
        font_id: FontId::proportional(12.5),
        color: base_color,
        ..Default::default()
    };
    let bold_fmt = TextFormat {
        font_id: FontId::proportional(12.5),
        color: FG,
        ..Default::default()
    };
    let code_fmt = TextFormat {
        font_id: FontId::monospace(11.5),
        color: FG,
        background: MUTED,
        ..Default::default()
    };

    let mut i = 0;
    let len = text.len();
    while i < len {
        if text[i..].starts_with("**")
            && let Some(end) = text[i + 2..].find("**")
        {
            job.append(&text[i + 2..i + 2 + end], 0.0, bold_fmt.clone());
            i += 4 + end;
            continue;
        }
        if text.as_bytes()[i] == b'`'
            && let Some(end) = text[i + 1..].find('`')
        {
            job.append(&text[i + 1..i + 1 + end], 0.0, code_fmt.clone());
            i += 2 + end;
            continue;
        }
        let ch_len = text[i..].chars().next().map_or(1, |c| c.len_utf8());
        let next = text[i + ch_len..]
            .find(['*', '`'])
            .map(|p| i + ch_len + p)
            .unwrap_or(len);
        job.append(&text[i..next], 0.0, normal.clone());
        i = next;
    }
    job
}

fn find_ascii_ci(haystack: &str, needle_lower_ascii: &str) -> Option<usize> {
    let h = haystack.as_bytes();
    let n = needle_lower_ascii.as_bytes();
    if n.is_empty() {
        return Some(0);
    }
    h.windows(n.len()).position(|w| w.eq_ignore_ascii_case(n))
}

pub fn normalize_html_to_markdown(input: &str) -> String {
    normalize_html_inner(input, 0)
}

fn normalize_html_inner(input: &str, depth: usize) -> String {
    if depth >= 8 {
        return decode_html_entities(input);
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(lt) = rest.find('<') {
        out.push_str(&decode_html_entities(&rest[..lt]));
        let after_lt = &rest[lt + 1..];
        let Some(gt) = after_lt.find('>') else {
            out.push('<');
            rest = after_lt;
            continue;
        };
        let tag_raw = after_lt[..gt].trim();
        let tag_name = tag_raw
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or("");
        rest = &after_lt[gt + 1..];

        if tag_name.eq_ignore_ascii_case("br")
            || tag_name.eq_ignore_ascii_case("p")
            || tag_name.eq_ignore_ascii_case("/p")
            || tag_name.eq_ignore_ascii_case("div")
            || tag_name.eq_ignore_ascii_case("/div")
            || tag_name.eq_ignore_ascii_case("summary")
            || tag_name.eq_ignore_ascii_case("/summary")
        {
            out.push('\n');
        } else if tag_name.eq_ignore_ascii_case("hr") {
            out.push_str("\n---\n");
        } else if tag_name.eq_ignore_ascii_case("h1") {
            out.push_str("\n# ");
        } else if tag_name.eq_ignore_ascii_case("h2") {
            out.push_str("\n## ");
        } else if tag_name.eq_ignore_ascii_case("h3") {
            out.push_str("\n### ");
        } else if tag_name.eq_ignore_ascii_case("h4") {
            out.push_str("\n#### ");
        } else if tag_name.eq_ignore_ascii_case("/h1")
            || tag_name.eq_ignore_ascii_case("/h2")
            || tag_name.eq_ignore_ascii_case("/h3")
            || tag_name.eq_ignore_ascii_case("/h4")
        {
            out.push('\n');
        } else if tag_name.eq_ignore_ascii_case("li") {
            out.push_str("\n- ");
        } else if tag_name.eq_ignore_ascii_case("/li") {
            out.push('\n');
        } else if tag_name.eq_ignore_ascii_case("b")
            || tag_name.eq_ignore_ascii_case("strong")
            || tag_name.eq_ignore_ascii_case("/b")
            || tag_name.eq_ignore_ascii_case("/strong")
        {
            out.push_str("**");
        } else if tag_name.eq_ignore_ascii_case("code")
            || tag_name.eq_ignore_ascii_case("/code")
        {
            out.push('`');
        } else if tag_name.eq_ignore_ascii_case("script")
            || tag_name.eq_ignore_ascii_case("style")
            || tag_name.eq_ignore_ascii_case("svg")
        {
            let close_tag = format!("</{}>", tag_name.to_ascii_lowercase());
            if let Some(end_idx) = find_ascii_ci(rest, &close_tag) {
                rest = &rest[end_idx + close_tag.len()..];
            }
        } else if tag_name.eq_ignore_ascii_case("iframe") {
            if !tag_raw.ends_with('/')
                && let Some(end_idx) = find_ascii_ci(rest, "</iframe>")
            {
                rest = &rest[end_idx + 9..];
            }
            if let Some(src) = extract_attr(tag_raw, "src")
                && (src.starts_with("http://") || src.starts_with("https://"))
            {
                out.push_str("\n[Video / Embed](");
                out.push_str(&src);
                out.push_str(")\n");
            }
        } else if tag_name.eq_ignore_ascii_case("video") {
            let mut video_src = extract_attr(tag_raw, "src");
            if !tag_raw.ends_with('/')
                && let Some(end_idx) = find_ascii_ci(rest, "</video>")
            {
                let inner = &rest[..end_idx];
                if video_src.is_none()
                    && let Some(src_pos) = find_ascii_ci(inner, "<source")
                {
                    video_src = extract_attr(&inner[src_pos..], "src");
                }
                rest = &rest[end_idx + 8..];
            }
            if let Some(src) = video_src
                && (src.starts_with("http://") || src.starts_with("https://"))
            {
                out.push_str("\n[Video](");
                out.push_str(&src);
                out.push_str(")\n");
            }
        } else if tag_name.eq_ignore_ascii_case("a") {
            if let Some(href) = extract_attr(tag_raw, "href")
                && let Some(end_a) = find_ascii_ci(rest, "</a>")
            {
                let raw_inner = &rest[..end_a];
                let inner = normalize_html_inner(raw_inner, depth + 1);
                let mut label = if let Some((alt, _)) = extract_standalone_image(inner.trim()) {
                    if !alt.is_empty() && !alt.eq_ignore_ascii_case("divider") {
                        alt.to_string()
                    } else {
                        String::new()
                    }
                } else {
                    inner.trim().to_string()
                };
                if label.is_empty()
                    && let Some(img_pos) = find_ascii_ci(raw_inner, "<img")
                    && let Some(alt) = extract_attr(&raw_inner[img_pos..], "alt")
                {
                    let alt_trimmed = alt.trim();
                    if !alt_trimmed.is_empty() && !alt_trimmed.eq_ignore_ascii_case("divider") {
                        label = alt_trimmed.to_string();
                    }
                }
                if label.is_empty() {
                    label = href
                        .trim_start_matches("https://")
                        .trim_start_matches("http://")
                        .split('/')
                        .next()
                        .unwrap_or(&href)
                        .to_string();
                }
                if !label.is_empty() {
                    out.push('[');
                    out.push_str(&label);
                    out.push_str("](");
                    out.push_str(&href);
                    out.push_str(") ");
                }
                rest = &rest[end_a + 4..];
            }
        } else if tag_name.eq_ignore_ascii_case("img") {
            if let Some(src) = extract_attr(tag_raw, "src")
                && (src.starts_with("http://") || src.starts_with("https://"))
                && !is_skippable_media_url(&src)
            {
                let alt = extract_attr(tag_raw, "alt").unwrap_or_default();
                let alt_clean = alt.trim();
                if !alt_clean.eq_ignore_ascii_case("divider") {
                    out.push_str("\n![");
                    out.push_str(alt_clean);
                    out.push_str("](");
                    out.push_str(&src);
                    out.push_str(")\n");
                }
            }
        }
        // <picture>, <source>, <details>, etc. are intentionally skipped
    }
    out.push_str(&decode_html_entities(rest));
    out
}

fn extract_attr(tag: &str, attr: &str) -> Option<String> {
    let needle = format!("{}=", attr.to_ascii_lowercase());
    let mut search_from = 0;
    while let Some(rel_idx) = find_ascii_ci(&tag[search_from..], &needle) {
        let idx = search_from + rel_idx;
        let boundary_ok = idx == 0
            || tag.as_bytes()[idx - 1].is_ascii_whitespace()
            || tag.as_bytes()[idx - 1] == b'<';
        if boundary_ok {
            let after = tag[idx + needle.len()..].trim_start();
            let quote = after.chars().next()?;
            if quote == '"' || quote == '\'' {
                let end = after[1..].find(quote)?;
                return Some(decode_html_entities(&after[1..1 + end]));
            } else {
                let end = after.find(char::is_whitespace).unwrap_or(after.len());
                return Some(decode_html_entities(&after[..end]));
            }
        }
        search_from = idx + needle.len();
    }
    None
}

fn decode_html_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
}

pub fn draw_migrate_modal(app: &mut OxideApp, ctx: &egui::Context) {
    let (t, y_offset) = modal_backdrop_and_offset(ctx, "migrate_modal", app.migrate_modal.open);
    if !app.migrate_modal.open {
        return;
    }

    let mut open = true;
    egui::Window::new("Copy & Update Mods to New MC Version")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, y_offset))
        .order(egui::Order::Foreground)
        .default_width(480.0)
        .show(ctx, |ui| {
            ui.multiply_opacity(t);
            if let Some(report) = &app.migrate_modal.report {
                ui.label(
                    RichText::new(format!(
                        "Created '{}' ({} · {})",
                        report.new_instance_name,
                        report.target_mc_version,
                        report.target_loader.display_name()
                    ))
                    .strong()
                    .color(SUCCESS),
                );
                ui.add_space(8.0);

                ui.label(
                    RichText::new(format!("Updated ({})", report.updated.len()))
                        .strong()
                        .color(FG),
                );
                ScrollArea::vertical()
                    .max_height(140.0)
                    .id_salt("mig_upd")
                    .show(ui, |ui| {
                        for u in &report.updated {
                            ui.label(
                                RichText::new(format!("+ {} ({})", u.new_filename, u.version_number))
                                    .size(12.0)
                                    .color(SUCCESS),
                            );
                        }
                        for d in &report.dependencies_added {
                            ui.label(
                                RichText::new(format!("+ {} (dependency)", d))
                                    .size(12.0)
                                    .color(MUTED_FG),
                            );
                        }
                    });

                if !report.skipped.is_empty() {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!("Skipped ({})", report.skipped.len()))
                            .strong()
                            .color(DESTRUCTIVE),
                    );
                    ScrollArea::vertical()
                        .max_height(120.0)
                        .id_salt("mig_skip")
                        .show(ui, |ui| {
                            for s in &report.skipped {
                                ui.label(
                                    RichText::new(format!("- {} ({})", s.filename, s.reason))
                                        .size(12.0)
                                        .color(DESTRUCTIVE),
                                );
                            }
                        });
                }

                ui.add_space(12.0);
                if ui.add(primary_button("Done")).clicked() {
                    app.migrate_modal.open = false;
                    app.migrate_modal.report = None;
                }
                return;
            }

            ui.label(RichText::new("Target Version").size(12.0).color(MUTED_FG));
            ui.add(
                egui::TextEdit::singleline(&mut app.migrate_modal.version_filter)
                    .desired_width(f32::INFINITY)
                    .hint_text("Filter e.g. 1.21.4 fabric..."),
            );

            ui.add_space(6.0);
            let options = build_unified_version_options(
                &app.mc_versions,
                false,
                false,
                &app.migrate_modal.version_filter,
            );
            let selected_label = format!(
                "{} · {}",
                app.migrate_modal.target_mc_version,
                app.migrate_modal.target_loader.display_name()
            );

            let mut selection_changed = false;
            egui::ComboBox::from_id_salt("mig_unified_combo")
                .selected_text(selected_label)
                .width(ui.available_width())
                .height(320.0)
                .show_ui(ui, |ui| {
                    for (mc_ver, loader, label) in &options {
                        let is_selected = app.migrate_modal.target_mc_version == *mc_ver
                            && app.migrate_modal.target_loader == *loader;
                        if ui.selectable_label(is_selected, label).clicked() && !is_selected {
                            app.migrate_modal.target_mc_version = mc_ver.clone();
                            app.migrate_modal.target_loader = *loader;
                            selection_changed = true;
                        }
                    }
                });
            if selection_changed {
                app.fetch_loader_versions_for_migrate();
            }

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if app.migrate_modal.loading_versions {
                    ui.spinner();
                    ui.label(
                        RichText::new("Resolving latest loader...")
                            .size(12.0)
                            .color(MUTED_FG),
                    );
                } else if let Some(lv) = &app.migrate_modal.target_loader_version {
                    ui.label(
                        RichText::new(format!("Loader: {}", lv))
                            .size(12.0)
                            .color(MUTED_FG),
                    );
                }
            });

            ui.add_space(8.0);
            ui.checkbox(
                &mut app.migrate_modal.copy_options_txt,
                "Copy options.txt & servers.dat",
            );

            ui.add_space(10.0);
            egui::Frame::new()
                .fill(MUTED)
                .corner_radius(6)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("Modrinth-matched mods will be updated automatically. Incompatible mods are skipped.")
                            .size(11.5)
                            .color(MUTED_FG),
                    );
                });

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let ready = !app.migrate_modal.target_mc_version.is_empty()
                    && app.migrate_modal.target_loader_version.is_some()
                    && !app.migrate_modal.loading_versions
                    && !app.migrate_modal.running;

                ui.add_enabled_ui(ready, |ui| {
                    if ui.add(primary_button("Copy & Update")).clicked() {
                        app.start_migration();
                    }
                });
                if app.migrate_modal.running {
                    ui.spinner();
                    ui.label(RichText::new("Migrating...").color(MUTED_FG));
                }
            });
        });

    if !open {
        app.migrate_modal.open = false;
        app.migrate_modal.report = None;
    }
}

fn format_downloads(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}k", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_layout_inline_job_utf8_safety() {
        let samples = [
            "🔥 **Hot** feature `code` 🎮",
            "✨ Emoji before *single* asterisk and **bold** — dash",
            "日本語テスト `インライン` **太字**",
            "İstanbul İı **unclosed bold",
            "`unclosed code with 🚀 emoji",
        ];
        for s in samples {
            let job = layout_inline_job(s, BODY_FG);
            assert!(!job.text.is_empty());
        }
    }

    #[test]
    fn test_normalize_html_media_and_unicode_safety() {
        let html = r#"
            <h2 align="center">🔥 Mod Showcase — İstanbul</h2>
            <p><img src="https://example.com/banner.gif" alt="Banner"></p>
            <p><a href="https://github.com/test"><img src="https://example.com/badge.gif" alt="GitHub"></a></p>
            <video controls><source src="https://cdn.example.com/demo.mp4" type="video/mp4"></video>
            <iframe src="https://www.youtube.com/embed/dQw4w9WgXcQ"></iframe>
            <script>alert('xss')</script>
            <style>.a { color: red; }</style>
            <svg><circle cx="10" cy="10" r="5"/></svg>
            <a href="https://example.com/broken
        "#;
        let md = normalize_html_to_markdown(html);
        assert!(md.contains("## 🔥 Mod Showcase — İstanbul"));
        assert!(md.contains("[GitHub](https://github.com/test)"));
        assert!(md.contains("[Video](https://cdn.example.com/demo.mp4)"));
        assert!(md.contains("[Video / Embed](https://www.youtube.com/embed/dQw4w9WgXcQ)"));
        assert!(!md.contains("alert('xss')"));
        assert!(!md.contains("color: red"));
    }

    #[test]
    fn test_nested_image_links_and_standalone_images() {
        let nested = "Check [![CurseForge](https://img.shields.io/cf.gif)](https://curseforge.com/mod) now!";
        let out = simplify_nested_image_links(nested);
        assert_eq!(out, "Check [CurseForge](https://curseforge.com/mod) now!");

        let stripped = strip_standalone_markdown_images("Before ![demo](https://example.com/a.gif) After");
        assert_eq!(stripped, "Before  After");
    }

    #[test]
    fn test_parse_modrinth_project_url() {
        assert_eq!(
            parse_modrinth_project_url("https://modrinth.com/mod/fabric-api"),
            Some((Some(ContentType::Mod), "fabric-api".to_string()))
        );
        assert_eq!(
            parse_modrinth_project_url("https://www.modrinth.com/resourcepack/faithful-32x?version=1.21"),
            Some((Some(ContentType::ResourcePack), "faithful-32x".to_string()))
        );
        assert_eq!(
            parse_modrinth_project_url("https://modrinth.com/shader/bsl-shaders#gallery"),
            Some((Some(ContentType::ShaderPack), "bsl-shaders".to_string()))
        );
        assert_eq!(
            parse_modrinth_project_url("https://modrinth.com/project/sodium"),
            Some((None, "sodium".to_string()))
        );
        assert_eq!(
            parse_modrinth_project_url("https://github.com/modrinth/code"),
            None
        );
    }

    #[test]
    fn test_normalize_html_preserves_img_media() {
        let html = r#"<p><img src="https://cdn.modrinth.com/data/abc/demo.gif" alt="Demo"></p>"#;
        let md = normalize_html_to_markdown(html);
        assert!(md.contains("![Demo](https://cdn.modrinth.com/data/abc/demo.gif)"));
    }

    #[test]
    fn test_multiline_linked_image_and_heading_image() {
        let raw = "[\n![Early Access](https://imgur.com/biQ7K4t.png)\n](https://ko-fi.com/freshlx/posts)\n#\n![Fresh Animations](https://imgur.com/1C9JtlS.png)\n";
        let norm = pre_normalize_markdown_blocks(raw);
        assert!(norm.contains("[![Early Access](https://imgur.com/biQ7K4t.png)](https://ko-fi.com/freshlx/posts)"));
        assert!(norm.contains("![Fresh Animations](https://imgur.com/1C9JtlS.png)"));

        let linked = extract_linked_image("[![Early Access](https://imgur.com/biQ7K4t.png)](https://ko-fi.com/freshlx/posts)");
        assert_eq!(
            linked,
            Some(("Early Access", "https://imgur.com/biQ7K4t.png", "https://ko-fi.com/freshlx/posts"))
        );

        assert_eq!(
            extract_standalone_image(strip_heading_prefix("# ![Fresh](https://imgur.com/1C9JtlS.png)")),
            Some(("Fresh", "https://imgur.com/1C9JtlS.png"))
        );
    }
}
