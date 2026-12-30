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
    GraalVM,
    Java,
    Steve,
}

impl IconKey {
    fn bytes(&self) -> &'static [u8] {
        match self {
            Self::Oxide => include_bytes!("../../../../assets/icons/oxide.png"),
            Self::Vanilla => include_bytes!("../../../../assets/icons/vanilla.png"),
            Self::Fabric => include_bytes!("../../../../assets/icons/fabric.png"),
            Self::Forge => include_bytes!("../../../../assets/icons/forge.png"),
            Self::NeoForge => include_bytes!("../../../../assets/icons/neoforge.png"),
            Self::Quilt => include_bytes!("../../../../assets/icons/quilt.png"),
            Self::ElyBy => include_bytes!("../../../../assets/icons/elyby.png"),
            Self::LittleSkin => include_bytes!("../../../../assets/icons/littleskin.png"),
            Self::Temurin => include_bytes!("../../../../assets/icons/temurin.png"),
            Self::Zulu => include_bytes!("../../../../assets/icons/zulu.png"),
            Self::GraalVM => include_bytes!("../../../../assets/icons/graalvm.png"),
            Self::Java => include_bytes!("../../../../assets/icons/java.png"),
            Self::Steve => include_bytes!("../../../../assets/icons/steve.png"),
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
            Self::GraalVM => "icon_graalvm",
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

/// Paints the embedded minimalist wallpaper across the launcher background with aspect-fill.
pub fn paint_app_background(ctx: &egui::Context, rect: Rect) {
    let id = egui::Id::new("oxide_bg_wallpaper");
    let tex = if let Some(handle) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        handle
    } else {
        let img = image::load_from_memory(include_bytes!("../../../../assets/bg.jpg"))
            .expect("Embedded background wallpaper must be valid")
            .to_rgba8();
        let size = [img.width() as usize, img.height() as usize];
        let color_img = ColorImage::from_rgba_unmultiplied(size, img.as_raw());
        let handle = ctx.load_texture("oxide_bg_wallpaper", color_img, TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(id, handle.clone()));
        handle
    };

    let tex_size = tex.size_vec2();
    let rect_size = rect.size();
    let uv = if tex_size.x > 0.0 && tex_size.y > 0.0 && rect_size.x > 0.0 && rect_size.y > 0.0 {
        let tex_aspect = tex_size.x / tex_size.y;
        let rect_aspect = rect_size.x / rect_size.y;
        if rect_aspect > tex_aspect {
            let v_scale = tex_aspect / rect_aspect;
            let v_pad = (1.0 - v_scale) * 0.5;
            Rect::from_min_max(pos2(0.0, v_pad), pos2(1.0, 1.0 - v_pad))
        } else {
            let u_scale = rect_aspect / tex_aspect;
            let u_pad = (1.0 - u_scale) * 0.5;
            Rect::from_min_max(pos2(u_pad, 0.0), pos2(1.0 - u_pad, 1.0))
        }
    } else {
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))
    };

    let painter = ctx.layer_painter(egui::LayerId::background());
    painter.image(tex.id(), rect, uv, Color32::WHITE);
    painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(12, 15, 19, 65));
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
        Some(JavaVendor::GraalVM) => IconKey::GraalVM,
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

fn paint_phosphor(p: &egui::Painter, rect: Rect, glyph: &str, color: Color32) {
    let size = rect.width().min(rect.height());
    let galley = p.layout_no_wrap(glyph.to_string(), egui::FontId::proportional(size), color);
    p.galley(
        pos2(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        color,
    );
}

/// Phosphor icons for sidebar navigation painted directly onto a `Painter`.
pub fn paint_nav_icon(p: &egui::Painter, rect: Rect, tab: NavTab, color: Color32) {
    use egui_phosphor::regular;
    let glyph = match tab {
        NavTab::Instances => regular::CUBE,
        NavTab::Runtimes => regular::COFFEE,
        NavTab::Accounts => regular::USER,
        NavTab::Settings => regular::SLIDERS_HORIZONTAL,
        NavTab::Updates => regular::CLOUD_ARROW_DOWN,
    };
    paint_phosphor(p, rect, glyph, color);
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
    Check,
    Update,
}

/// Crisp Phosphor icons painted directly onto a `Painter`.
pub fn paint_ui_icon(p: &egui::Painter, rect: Rect, icon: UiIcon, color: Color32) {
    use egui_phosphor::regular;
    let glyph = match icon {
        UiIcon::ArrowLeft => regular::ARROW_LEFT,
        UiIcon::ChevronLeft => regular::CARET_LEFT,
        UiIcon::ChevronRight => regular::CARET_RIGHT,
        UiIcon::Play => regular::PLAY,
        UiIcon::Stop => regular::STOP,
        UiIcon::Folder => regular::FOLDER_OPEN,
        UiIcon::Trash => regular::TRASH,
        UiIcon::Refresh => regular::ARROWS_CLOCKWISE,
        UiIcon::Download => regular::DOWNLOAD_SIMPLE,
        UiIcon::ExternalLink => regular::ARROW_SQUARE_OUT,
        UiIcon::CopyMigrate => regular::COPY,
        UiIcon::Plus => regular::PLUS,
        UiIcon::Code => regular::CODE,
        UiIcon::Book => regular::BOOK_OPEN,
        UiIcon::Bug => regular::BUG,
        UiIcon::Video => regular::VIDEO_CAMERA,
        UiIcon::Check => regular::CHECK,
        UiIcon::Update => regular::ARROW_CIRCLE_UP,
    };
    paint_phosphor(p, rect, glyph, color);
}
