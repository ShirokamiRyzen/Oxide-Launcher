use crate::app::NavTab;
use crate::auth::yggdrasil::YggdrasilPreset;
use crate::models::{Account, AccountKind, JavaVendor, LoaderType};
use egui::{Color32, ColorImage, Rect, Sense, Stroke, TextureHandle, TextureOptions, Vec2, pos2};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IconKey {
    Oxide,
    Vanilla,
    Fabric,
    Forge,
    NeoForge,
    Quilt,
    ElyBy,
    LittleSkin,
    Temurin,
    Zulu,
    Java,
    Steve,
}

impl IconKey {
    fn bytes(&self) -> &'static [u8] {
        match self {
            Self::Oxide => include_bytes!("../../assets/icons/oxide.png"),
            Self::Vanilla => include_bytes!("../../assets/icons/vanilla.png"),
            Self::Fabric => include_bytes!("../../assets/icons/fabric.png"),
            Self::Forge => include_bytes!("../../assets/icons/forge.png"),
            Self::NeoForge => include_bytes!("../../assets/icons/neoforge.png"),
            Self::Quilt => include_bytes!("../../assets/icons/quilt.png"),
            Self::ElyBy => include_bytes!("../../assets/icons/elyby.png"),
            Self::LittleSkin => include_bytes!("../../assets/icons/littleskin.png"),
            Self::Temurin => include_bytes!("../../assets/icons/temurin.png"),
            Self::Zulu => include_bytes!("../../assets/icons/zulu.png"),
            Self::Java => include_bytes!("../../assets/icons/java.png"),
            Self::Steve => include_bytes!("../../assets/icons/steve.png"),
        }
    }

    fn id_name(&self) -> &'static str {
        match self {
            Self::Oxide => "icon_oxide",
            Self::Vanilla => "icon_vanilla",
            Self::Fabric => "icon_fabric",
            Self::Forge => "icon_forge",
            Self::NeoForge => "icon_neoforge",
            Self::Quilt => "icon_quilt",
            Self::ElyBy => "icon_elyby",
            Self::LittleSkin => "icon_littleskin",
            Self::Temurin => "icon_temurin",
            Self::Zulu => "icon_zulu",
            Self::Java => "icon_java",
            Self::Steve => "icon_steve",
        }
    }
}

fn get_or_load_texture(ctx: &egui::Context, key: IconKey) -> TextureHandle {
    let id = egui::Id::new(("oxide_icon", key));
    if let Some(handle) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return handle;
    }

    let img = image::load_from_memory(key.bytes())
        .expect("Embedded PNG icon must be valid")
        .to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color_img = ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    let handle = ctx.load_texture(key.id_name(), color_img, TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, handle.clone()));
    handle
}

pub fn draw_icon_asset(ui: &mut egui::Ui, key: IconKey, size: f32) {
    let tex = get_or_load_texture(ui.ctx(), key);
    ui.add(
        egui::Image::new(&tex)
            .fit_to_exact_size(Vec2::splat(size))
            .corner_radius(4.0),
    );
}

/// Decodes the embedded Oxide Launcher icon for the native OS window/taskbar.
pub fn build_window_icon() -> egui::IconData {
    let img = image::load_from_memory(IconKey::Oxide.bytes())
        .expect("Embedded Oxide icon must be valid")
        .resize_exact(64, 64, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    egui::IconData {
        rgba: img.into_raw(),
        width: 64,
        height: 64,
    }
}

pub fn draw_oxide_logo(ui: &mut egui::Ui, size: f32) {
    draw_icon_asset(ui, IconKey::Oxide, size);
}

pub fn draw_loader_icon(ui: &mut egui::Ui, loader: LoaderType, size: f32) {
    let key = match loader {
        LoaderType::Vanilla => IconKey::Vanilla,
        LoaderType::Fabric => IconKey::Fabric,
        LoaderType::Forge => IconKey::Forge,
        LoaderType::NeoForge => IconKey::NeoForge,
        LoaderType::Quilt => IconKey::Quilt,
    };
    draw_icon_asset(ui, key, size);
}

pub fn draw_account_avatar(
    ui: &mut egui::Ui,
    account: &Account,
    head_png: Option<&[u8]>,
    size: f32,
) {
    if let Some(bytes) = head_png {
        let key = egui::Id::new(("account_head", &account.id, bytes.len(), bytes.get(0..8)));
        let tex = if let Some(h) = ui.ctx().data(|d| d.get_temp::<TextureHandle>(key)) {
            h
        } else if let Ok(img) = image::load_from_memory(bytes) {
            let rgba = img.to_rgba8();
            let sz = [rgba.width() as usize, rgba.height() as usize];
            let color_img = ColorImage::from_rgba_unmultiplied(sz, rgba.as_raw());
            let h = ui.ctx().load_texture(
                format!("head_{}", account.id),
                color_img,
                TextureOptions::NEAREST,
            );
            ui.ctx().data_mut(|d| d.insert_temp(key, h.clone()));
            h
        } else {
            draw_provider_icon(ui, &account.kind, size);
            return;
        };
        ui.add(
            egui::Image::new(&tex)
                .fit_to_exact_size(Vec2::splat(size))
                .corner_radius(4.0),
        );
    } else {
        draw_provider_icon(ui, &account.kind, size);
    }
}

pub fn draw_mod_icon(
    ui: &mut egui::Ui,
    project_id: &str,
    png_bytes: Option<&[u8]>,
    size: f32,
) {
    if let Some(bytes) = png_bytes {
        let key = egui::Id::new(("mod_icon", project_id, bytes.len()));
        let tex = if let Some(h) = ui.ctx().data(|d| d.get_temp::<TextureHandle>(key)) {
            h
        } else if let Ok(img) = image::load_from_memory(bytes) {
            let rgba = img.to_rgba8();
            let sz = [rgba.width() as usize, rgba.height() as usize];
            let color_img = ColorImage::from_rgba_unmultiplied(sz, rgba.as_raw());
            let h = ui.ctx().load_texture(
                format!("mod_{}", project_id),
                color_img,
                TextureOptions::LINEAR,
            );
            ui.ctx().data_mut(|d| d.insert_temp(key, h.clone()));
            h
        } else {
            draw_mod_placeholder(ui, size);
            return;
        };
        ui.add(
            egui::Image::new(&tex)
                .fit_to_exact_size(Vec2::splat(size))
                .corner_radius(6.0),
        );
    } else {
        draw_mod_placeholder(ui, size);
    }
}

fn draw_mod_placeholder(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 6.0, crate::ui::MUTED);
    p.rect_stroke(
        rect,
        6.0,
        Stroke::new(1.0_f32, crate::ui::BORDER),
        egui::StrokeKind::Inside,
    );
}

pub fn draw_provider_icon(ui: &mut egui::Ui, kind: &AccountKind, size: f32) {
    match kind {
        AccountKind::Offline => draw_icon_asset(ui, IconKey::Steve, size),
        AccountKind::Official { .. } => draw_microsoft_squares(ui, size),
        AccountKind::Yggdrasil { api_url, .. } => {
            let lower = api_url.to_lowercase();
            if lower.contains("ely.by") {
                draw_icon_asset(ui, IconKey::ElyBy, size);
            } else if lower.contains("littleskin") {
                draw_icon_asset(ui, IconKey::LittleSkin, size);
            } else {
                draw_custom_yggdrasil_icon(ui, size);
            }
        }
    }
}

pub fn draw_preset_icon(ui: &mut egui::Ui, preset: YggdrasilPreset, size: f32) {
    match preset {
        YggdrasilPreset::ElyBy => draw_icon_asset(ui, IconKey::ElyBy, size),
        YggdrasilPreset::LittleSkin => draw_icon_asset(ui, IconKey::LittleSkin, size),
        YggdrasilPreset::Custom => draw_custom_yggdrasil_icon(ui, size),
    }
}

pub fn draw_java_icon(ui: &mut egui::Ui, vendor: Option<JavaVendor>, size: f32) {
    let key = match vendor {
        Some(JavaVendor::Temurin) => IconKey::Temurin,
        Some(JavaVendor::Zulu) => IconKey::Zulu,
        None => IconKey::Java,
    };
    draw_icon_asset(ui, key, size);
}

fn draw_custom_yggdrasil_icon(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter();
    let r = rect.shrink(1.0);
    let c = r.center();
    p.rect_filled(r, 4.0, Color32::from_rgb(79, 70, 229));
    let s = Stroke::new(1.5_f32, Color32::WHITE);
    p.circle_stroke(pos2(c.x - size * 0.10, c.y), size * 0.12, s);
    p.line_segment([pos2(c.x + size * 0.02, c.y), pos2(c.x + size * 0.24, c.y)], s);
    p.line_segment(
        [
            pos2(c.x + size * 0.18, c.y),
            pos2(c.x + size * 0.18, c.y + size * 0.10),
        ],
        s,
    );
}

fn draw_microsoft_squares(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter();
    let r = rect.shrink(2.0);
    let half = r.size() * 0.45;
    let gap = r.size() * 0.10;
    p.rect_filled(Rect::from_min_size(r.min, half), 1.0, Color32::from_rgb(242, 80, 34));
    p.rect_filled(
        Rect::from_min_size(pos2(r.min.x + half.x + gap.x, r.min.y), half),
        1.0,
        Color32::from_rgb(127, 186, 0),
    );
    p.rect_filled(
        Rect::from_min_size(pos2(r.min.x, r.min.y + half.y + gap.y), half),
        1.0,
        Color32::from_rgb(0, 164, 239),
    );
    p.rect_filled(
        Rect::from_min_size(r.min + half + gap, half),
        1.0,
        Color32::from_rgb(255, 185, 0),
    );
}

/// Clean 15px stroke icons for sidebar navigation painted directly onto a `Painter`.
pub fn paint_nav_icon(p: &egui::Painter, rect: Rect, tab: NavTab, color: Color32) {
    let size = rect.width().min(rect.height());
    let s = Stroke::new(1.4_f32, color);
    let c = rect.center();

    match tab {
        NavTab::Instances => {
            let r = size * 0.40;
            let dx = r * 0.866;
            let dy = r * 0.5;
            let top = pos2(c.x, c.y - r);
            let tr = pos2(c.x + dx, c.y - dy);
            let br = pos2(c.x + dx, c.y + dy);
            let bot = pos2(c.x, c.y + r);
            let bl = pos2(c.x - dx, c.y + dy);
            let tl = pos2(c.x - dx, c.y - dy);
            p.line_segment([top, tr], s);
            p.line_segment([tr, br], s);
            p.line_segment([br, bot], s);
            p.line_segment([bot, bl], s);
            p.line_segment([bl, tl], s);
            p.line_segment([tl, top], s);
            p.line_segment([tl, c], s);
            p.line_segment([tr, c], s);
            p.line_segment([c, bot], s);
        }
        NavTab::Runtimes => {
            let cup = Rect::from_min_max(
                pos2(c.x - size * 0.28, c.y - size * 0.08),
                pos2(c.x + size * 0.18, c.y + size * 0.36),
            );
            p.rect_stroke(cup, 2.0, s, egui::StrokeKind::Middle);
            p.circle_stroke(pos2(c.x + size * 0.24, c.y + size * 0.12), size * 0.11, s);
            p.line_segment(
                [
                    pos2(c.x - size * 0.14, c.y - size * 0.22),
                    pos2(c.x - size * 0.14, c.y - size * 0.38),
                ],
                s,
            );
            p.line_segment(
                [
                    pos2(c.x + size * 0.04, c.y - size * 0.22),
                    pos2(c.x + size * 0.04, c.y - size * 0.38),
                ],
                s,
            );
        }
        NavTab::Accounts => {
            p.circle_stroke(pos2(c.x, c.y - size * 0.18), size * 0.18, s);
            p.rect_stroke(
                Rect::from_min_max(
                    pos2(c.x - size * 0.30, c.y + size * 0.08),
                    pos2(c.x + size * 0.30, c.y + size * 0.38),
                ),
                4.0,
                s,
                egui::StrokeKind::Middle,
            );
        }
        NavTab::Settings => {
            let y1 = c.y - size * 0.18;
            let y2 = c.y + size * 0.18;
            let x_l = c.x - size * 0.36;
            let x_r = c.x + size * 0.36;
            p.line_segment([pos2(x_l, y1), pos2(x_r, y1)], s);
            p.line_segment([pos2(x_l, y2), pos2(x_r, y2)], s);
            p.circle_filled(pos2(c.x - size * 0.12, y1), size * 0.11, color);
            p.circle_filled(pos2(c.x + size * 0.14, y2), size * 0.11, color);
        }
        NavTab::Updates => {
            // Download arrow into tray
            p.line_segment(
                [
                    pos2(c.x, c.y - size * 0.34),
                    pos2(c.x, c.y + size * 0.12),
                ],
                s,
            );
            p.line_segment(
                [
                    pos2(c.x - size * 0.18, c.y - size * 0.04),
                    pos2(c.x, c.y + size * 0.14),
                ],
                s,
            );
            p.line_segment(
                [
                    pos2(c.x + size * 0.18, c.y - size * 0.04),
                    pos2(c.x, c.y + size * 0.14),
                ],
                s,
            );
            p.line_segment(
                [
                    pos2(c.x - size * 0.32, c.y + size * 0.18),
                    pos2(c.x - size * 0.32, c.y + size * 0.34),
                ],
                s,
            );
            p.line_segment(
                [
                    pos2(c.x - size * 0.32, c.y + size * 0.34),
                    pos2(c.x + size * 0.32, c.y + size * 0.34),
                ],
                s,
            );
            p.line_segment(
                [
                    pos2(c.x + size * 0.32, c.y + size * 0.34),
                    pos2(c.x + size * 0.32, c.y + size * 0.18),
                ],
                s,
            );
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiIcon {
    ArrowLeft,
    ChevronLeft,
    ChevronRight,
    Play,
    Stop,
    Folder,
    Trash,
    Refresh,
    Download,
    ExternalLink,
    CopyMigrate,
    Plus,
    Code,
    Book,
    Bug,
    Video,
}

/// Crisp 14-16px vector icons painted directly onto a `Painter`.
pub fn paint_ui_icon(p: &egui::Painter, rect: Rect, icon: UiIcon, color: Color32) {
    let sz = rect.width().min(rect.height());
    let s = Stroke::new(1.5_f32, color);
    let c = rect.center();

    match icon {
        UiIcon::ArrowLeft => {
            p.line_segment([pos2(c.x - sz * 0.34, c.y), pos2(c.x + sz * 0.34, c.y)], s);
            p.line_segment([pos2(c.x - sz * 0.34, c.y), pos2(c.x - sz * 0.04, c.y - sz * 0.28)], s);
            p.line_segment([pos2(c.x - sz * 0.34, c.y), pos2(c.x - sz * 0.04, c.y + sz * 0.28)], s);
        }
        UiIcon::ChevronLeft => {
            p.line_segment([pos2(c.x + sz * 0.14, c.y - sz * 0.30), pos2(c.x - sz * 0.16, c.y)], s);
            p.line_segment([pos2(c.x - sz * 0.16, c.y), pos2(c.x + sz * 0.14, c.y + sz * 0.30)], s);
        }
        UiIcon::ChevronRight => {
            p.line_segment([pos2(c.x - sz * 0.14, c.y - sz * 0.30), pos2(c.x + sz * 0.16, c.y)], s);
            p.line_segment([pos2(c.x + sz * 0.16, c.y), pos2(c.x - sz * 0.14, c.y + sz * 0.30)], s);
        }
        UiIcon::Play => {
            let pts = vec![
                pos2(c.x - sz * 0.24, c.y - sz * 0.32),
                pos2(c.x + sz * 0.34, c.y),
                pos2(c.x - sz * 0.24, c.y + sz * 0.32),
            ];
            p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        UiIcon::Stop => {
            let sq = Rect::from_center_size(c, Vec2::splat(sz * 0.54));
            p.rect_filled(sq, 2.0, color);
        }
        UiIcon::Folder => {
            let body = Rect::from_min_max(
                pos2(c.x - sz * 0.38, c.y - sz * 0.20),
                pos2(c.x + sz * 0.38, c.y + sz * 0.32),
            );
            p.rect_stroke(body, 2.0, s, egui::StrokeKind::Middle);
            p.line_segment(
                [
                    pos2(c.x - sz * 0.38, c.y - sz * 0.20),
                    pos2(c.x - sz * 0.38, c.y - sz * 0.32),
                ],
                s,
            );
            p.line_segment(
                [
                    pos2(c.x - sz * 0.38, c.y - sz * 0.32),
                    pos2(c.x - sz * 0.06, c.y - sz * 0.32),
                ],
                s,
            );
            p.line_segment(
                [
                    pos2(c.x - sz * 0.06, c.y - sz * 0.32),
                    pos2(c.x + sz * 0.04, c.y - sz * 0.20),
                ],
                s,
            );
        }
        UiIcon::Trash => {
            p.line_segment([pos2(c.x - sz * 0.34, c.y - sz * 0.24), pos2(c.x + sz * 0.34, c.y - sz * 0.24)], s);
            p.line_segment([pos2(c.x - sz * 0.14, c.y - sz * 0.36), pos2(c.x + sz * 0.14, c.y - sz * 0.36)], s);
            let bin = Rect::from_min_max(
                pos2(c.x - sz * 0.25, c.y - sz * 0.24),
                pos2(c.x + sz * 0.25, c.y + sz * 0.36),
            );
            p.rect_stroke(bin, 1.5, s, egui::StrokeKind::Middle);
            p.line_segment([pos2(c.x - sz * 0.08, c.y - sz * 0.08), pos2(c.x - sz * 0.08, c.y + sz * 0.20)], s);
            p.line_segment([pos2(c.x + sz * 0.08, c.y - sz * 0.08), pos2(c.x + sz * 0.08, c.y + sz * 0.20)], s);
        }
        UiIcon::Refresh => {
            let r = sz * 0.32;
            let mut pts = Vec::with_capacity(14);
            for i in 0..14 {
                let a = -0.35 + (i as f32 / 13.0) * 4.8;
                pts.push(pos2(c.x + r * a.cos(), c.y + r * a.sin()));
            }
            p.add(egui::Shape::line(pts, s));
            let tip = pos2(c.x + r * (-0.35f32).cos(), c.y + r * (-0.35f32).sin());
            p.line_segment([tip, pos2(tip.x - sz * 0.18, tip.y - sz * 0.04)], s);
            p.line_segment([tip, pos2(tip.x + sz * 0.02, tip.y - sz * 0.18)], s);
        }
        UiIcon::Download => {
            p.line_segment([pos2(c.x, c.y - sz * 0.34), pos2(c.x, c.y + sz * 0.14)], s);
            p.line_segment([pos2(c.x - sz * 0.20, c.y - sz * 0.04), pos2(c.x, c.y + sz * 0.16)], s);
            p.line_segment([pos2(c.x + sz * 0.20, c.y - sz * 0.04), pos2(c.x, c.y + sz * 0.16)], s);
            p.line_segment([pos2(c.x - sz * 0.32, c.y + sz * 0.18), pos2(c.x - sz * 0.32, c.y + sz * 0.34)], s);
            p.line_segment([pos2(c.x - sz * 0.32, c.y + sz * 0.34), pos2(c.x + sz * 0.32, c.y + sz * 0.34)], s);
            p.line_segment([pos2(c.x + sz * 0.32, c.y + sz * 0.34), pos2(c.x + sz * 0.32, c.y + sz * 0.18)], s);
        }
        UiIcon::ExternalLink => {
            p.line_segment([pos2(c.x - sz * 0.32, c.y - sz * 0.18), pos2(c.x - sz * 0.32, c.y + sz * 0.32)], s);
            p.line_segment([pos2(c.x - sz * 0.32, c.y + sz * 0.32), pos2(c.x + sz * 0.18, c.y + sz * 0.32)], s);
            p.line_segment([pos2(c.x + sz * 0.18, c.y + sz * 0.32), pos2(c.x + sz * 0.18, c.y + sz * 0.08)], s);
            p.line_segment([pos2(c.x - sz * 0.32, c.y - sz * 0.18), pos2(c.x - sz * 0.08, c.y - sz * 0.18)], s);
            p.line_segment([pos2(c.x - sz * 0.04, c.y + sz * 0.04), pos2(c.x + sz * 0.34, c.y - sz * 0.34)], s);
            p.line_segment([pos2(c.x + sz * 0.08, c.y - sz * 0.34), pos2(c.x + sz * 0.34, c.y - sz * 0.34)], s);
            p.line_segment([pos2(c.x + sz * 0.34, c.y - sz * 0.34), pos2(c.x + sz * 0.34, c.y - sz * 0.08)], s);
        }
        UiIcon::CopyMigrate => {
            let back = Rect::from_min_max(
                pos2(c.x - sz * 0.34, c.y - sz * 0.34),
                pos2(c.x + sz * 0.10, c.y + sz * 0.14),
            );
            let front = Rect::from_min_max(
                pos2(c.x - sz * 0.10, c.y - sz * 0.14),
                pos2(c.x + sz * 0.34, c.y + sz * 0.34),
            );
            p.rect_stroke(back, 2.0, s, egui::StrokeKind::Middle);
            p.rect_filled(front, 2.0, crate::ui::CARD);
            p.rect_stroke(front, 2.0, s, egui::StrokeKind::Middle);
        }
        UiIcon::Plus => {
            p.line_segment([pos2(c.x - sz * 0.30, c.y), pos2(c.x + sz * 0.30, c.y)], s);
            p.line_segment([pos2(c.x, c.y - sz * 0.30), pos2(c.x, c.y + sz * 0.30)], s);
        }
        UiIcon::Code => {
            p.line_segment([pos2(c.x - sz * 0.16, c.y - sz * 0.22), pos2(c.x - sz * 0.36, c.y)], s);
            p.line_segment([pos2(c.x - sz * 0.36, c.y), pos2(c.x - sz * 0.16, c.y + sz * 0.22)], s);
            p.line_segment([pos2(c.x + sz * 0.16, c.y - sz * 0.22), pos2(c.x + sz * 0.36, c.y)], s);
            p.line_segment([pos2(c.x + sz * 0.36, c.y), pos2(c.x + sz * 0.16, c.y + sz * 0.22)], s);
            p.line_segment([pos2(c.x + sz * 0.06, c.y - sz * 0.26), pos2(c.x - sz * 0.06, c.y + sz * 0.26)], s);
        }
        UiIcon::Book => {
            let book = Rect::from_min_max(
                pos2(c.x - sz * 0.32, c.y - sz * 0.30),
                pos2(c.x + sz * 0.32, c.y + sz * 0.30),
            );
            p.rect_stroke(book, 2.0, s, egui::StrokeKind::Middle);
            p.line_segment([pos2(c.x, c.y - sz * 0.30), pos2(c.x, c.y + sz * 0.30)], s);
        }
        UiIcon::Bug => {
            p.circle_stroke(pos2(c.x, c.y + sz * 0.06), sz * 0.22, s);
            p.line_segment([pos2(c.x - sz * 0.14, c.y - sz * 0.16), pos2(c.x - sz * 0.26, c.y - sz * 0.32)], s);
            p.line_segment([pos2(c.x + sz * 0.14, c.y - sz * 0.16), pos2(c.x + sz * 0.26, c.y - sz * 0.32)], s);
            p.line_segment([pos2(c.x - sz * 0.22, c.y + sz * 0.02), pos2(c.x - sz * 0.38, c.y - sz * 0.04)], s);
            p.line_segment([pos2(c.x + sz * 0.22, c.y + sz * 0.02), pos2(c.x + sz * 0.38, c.y - sz * 0.04)], s);
            p.line_segment([pos2(c.x - sz * 0.22, c.y + sz * 0.18), pos2(c.x - sz * 0.36, c.y + sz * 0.26)], s);
            p.line_segment([pos2(c.x + sz * 0.22, c.y + sz * 0.18), pos2(c.x + sz * 0.36, c.y + sz * 0.26)], s);
        }
        UiIcon::Video => {
            let box_r = Rect::from_min_max(
                pos2(c.x - sz * 0.36, c.y - sz * 0.24),
                pos2(c.x + sz * 0.16, c.y + sz * 0.24),
            );
            p.rect_stroke(box_r, 2.0, s, egui::StrokeKind::Middle);
            p.line_segment([pos2(c.x + sz * 0.16, c.y - sz * 0.08), pos2(c.x + sz * 0.38, c.y - sz * 0.20)], s);
            p.line_segment([pos2(c.x + sz * 0.38, c.y - sz * 0.20), pos2(c.x + sz * 0.38, c.y + sz * 0.20)], s);
            p.line_segment([pos2(c.x + sz * 0.38, c.y + sz * 0.20), pos2(c.x + sz * 0.16, c.y + sz * 0.08)], s);
        }
    }
}
