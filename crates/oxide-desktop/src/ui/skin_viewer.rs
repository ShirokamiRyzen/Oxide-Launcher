use crate::ui::{
    BORDER, BORDER_HOVER, FG, HOVER, MUTED, MUTED_FG, SUCCESS, badge, card_frame, lerp_color,
    outline_button, segmented_tabs,
};
use egui::{Color32, ColorImage, RichText, Sense, Stroke, TextureHandle, TextureOptions, Vec2};
use image::RgbaImage;
use std::collections::hash_map::DefaultHasher;
use std::f32::consts::PI;
use std::hash::{Hash, Hasher};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SkinAnimMode {
    #[default]
    Idle,
    Walk,
    Paused,
}

pub enum SkinViewerAction {
    None,
    PickCape(std::path::PathBuf),
    ClearCape,
}

pub struct SkinViewerState {
    pub preview_account_id: Option<String>,
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub anim_mode: SkinAnimMode,
    pub auto_rotate: bool,
    pub show_layers: bool,
    pub show_cape: bool,
    pub slim_override: Option<bool>,
    cached_skin_key: u64,
    cached_skin: RgbaImage,
    cached_cape_key: u64,
    cached_cape: Option<RgbaImage>,
    framebuffer_tex: Option<TextureHandle>,
    last_render_sig: u64,
    anim_time: f32,
    last_frame_time: Option<f64>,
}

impl Default for SkinViewerState {
    fn default() -> Self {
        Self {
            preview_account_id: None,
            yaw: 0.42,
            pitch: 0.12,
            zoom: 1.0,
            anim_mode: SkinAnimMode::Idle,
            auto_rotate: false,
            show_layers: true,
            show_cape: true,
            slim_override: None,
            cached_skin_key: 0,
            cached_skin: default_steve_skin(),
            cached_cape_key: 0,
            cached_cape: None,
            framebuffer_tex: None,
            last_render_sig: 0,
            anim_time: 0.0,
            last_frame_time: None,
        }
    }
}

impl SkinViewerState {
    pub fn invalidate_textures(&mut self) {
        self.cached_skin_key = 0;
        self.cached_cape_key = 0;
        self.last_render_sig = 0;
    }

    pub fn reset_camera(&mut self) {
        self.yaw = 0.42;
        self.pitch = 0.12;
        self.zoom = 1.0;
        self.last_render_sig = 0;
    }

    fn ensure_skin_loaded(&mut self, skin_bytes: Option<&[u8]>) {
        let key = bytes_key(skin_bytes);
        if key != self.cached_skin_key {
            self.cached_skin = skin_bytes
                .and_then(|b| image::load_from_memory(b).ok())
                .map(|img| img.to_rgba8())
                .unwrap_or_else(default_steve_skin);
            self.cached_skin_key = key;
            self.last_render_sig = 0;
        }
    }

    fn ensure_cape_loaded(&mut self, cape_bytes: Option<&[u8]>) {
        let key = bytes_key(cape_bytes);
        if key != self.cached_cape_key {
            self.cached_cape = cape_bytes
                .and_then(|b| image::load_from_memory(b).ok())
                .map(|img| img.to_rgba8());
            self.cached_cape_key = key;
            self.last_render_sig = 0;
        }
    }
}

fn bytes_key(bytes: Option<&[u8]>) -> u64 {
    let mut h = DefaultHasher::new();
    match bytes {
        Some(b) => {
            1u8.hash(&mut h);
            b.len().hash(&mut h);
            if let Some(head) = b.get(..64) {
                head.hash(&mut h);
            }
            if let Some(tail) = b.len().checked_sub(64).and_then(|i| b.get(i..)) {
                tail.hash(&mut h);
            }
        }
        None => {
            2u8.hash(&mut h);
        }
    }
    h.finish()
}

/// Loads the embedded official 64x64 Classic Minecraft Steve skin as fallback when no skin is available.
pub fn default_steve_skin() -> RgbaImage {
    image::load_from_memory(include_bytes!("../../../../assets/skins/steve.png"))
        .expect("Embedded Steve skin must be valid")
        .to_rgba8()
}

/// Auto-detects whether a skin texture is Slim (3px arms) by checking the 2px strip
/// `(54..56, 20..32)` on the right arm texture that is transparent on Alex/Slim skins.
pub fn detect_slim_from_skin(img: &RgbaImage) -> bool {
    if img.height() < img.width() || img.width() < 64 {
        return false;
    }
    let scale = (img.width() / 64).max(1);
    for y in (20 * scale)..(32 * scale).min(img.height()) {
        for x in (54 * scale)..(56 * scale).min(img.width()) {
            if img.get_pixel(x, y).0[3] > 0 {
                return false;
            }
        }
    }
    true
}

#[derive(Debug, Clone, Copy)]
struct Vec3 {
    x: f32,
    y: f32,
    z: f32,
}

impl Vec3 {
    const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }

    fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }

    fn scale(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s)
    }

    fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    fn cross(self, o: Self) -> Self {
        Self::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }

    fn normalize(self) -> Self {
        let len = self.dot(self).sqrt();
        if len > 1e-6 {
            self.scale(1.0 / len)
        } else {
            Self::new(0.0, 0.0, 1.0)
        }
    }

    fn rotate_x(self, a: f32) -> Self {
        let (s, c) = a.sin_cos();
        Self::new(self.x, self.y * c - self.z * s, self.y * s + self.z * c)
    }

    fn rotate_y(self, a: f32) -> Self {
        let (s, c) = a.sin_cos();
        Self::new(self.x * c + self.z * s, self.y, -self.x * s + self.z * c)
    }

    fn rotate_z(self, a: f32) -> Self {
        let (s, c) = a.sin_cos();
        Self::new(self.x * c - self.y * s, self.x * s + self.y * c, self.z)
    }
}

#[derive(Clone, Copy)]
struct FaceUv {
    u: f32,
    v: f32,
    w: f32,
    h: f32,
    flip_u: bool,
}

impl FaceUv {
    const fn new(u: f32, v: f32, w: f32, h: f32) -> Self {
        Self {
            u,
            v,
            w,
            h,
            flip_u: false,
        }
    }

    const fn flipped_u(u: f32, v: f32, w: f32, h: f32) -> Self {
        Self {
            u,
            v,
            w,
            h,
            flip_u: true,
        }
    }
}

struct BoxUv {
    top: FaceUv,
    bottom: FaceUv,
    left: FaceUv,
    front: FaceUv,
    right: FaceUv,
    back: FaceUv,
}

impl BoxUv {
    /// Standard Minecraft box UV layout starting at `(ox, oy)` for box dimensions `(w, h, d)`.
    const fn standard(ox: f32, oy: f32, w: f32, h: f32, d: f32) -> Self {
        Self {
            top: FaceUv::new(ox + d, oy, w, d),
            bottom: FaceUv::new(ox + d + w, oy, w, d),
            left: FaceUv::new(ox, oy + d, d, h),
            front: FaceUv::new(ox + d, oy + d, w, h),
            right: FaceUv::new(ox + d + w, oy + d, d, h),
            back: FaceUv::new(ox + d + w + d, oy + d, w, h),
        }
    }

    /// Mirrored UV layout for legacy 64x32 skins on left arm / left leg.
    const fn mirrored_standard(ox: f32, oy: f32, w: f32, h: f32, d: f32) -> Self {
        Self {
            top: FaceUv::flipped_u(ox + d, oy, w, d),
            bottom: FaceUv::flipped_u(ox + d + w, oy, w, d),
            left: FaceUv::flipped_u(ox + d + w, oy + d, d, h),
            front: FaceUv::flipped_u(ox + d, oy + d, w, h),
            right: FaceUv::flipped_u(ox, oy + d, d, h),
            back: FaceUv::flipped_u(ox + d + w + d, oy + d, w, h),
        }
    }
}

struct PartSpec<'a> {
    size: Vec3,
    center: Vec3,
    pivot: Vec3,
    local_rot: Vec3,
    uv: BoxUv,
    tex: &'a RgbaImage,
    tex_w: f32,
    tex_h: f32,
    alpha_cutout: bool,
}

struct Pose {
    head_yaw: f32,
    head_pitch: f32,
    right_arm_x: f32,
    right_arm_z: f32,
    left_arm_x: f32,
    left_arm_z: f32,
    right_leg_x: f32,
    left_leg_x: f32,
    cape_x: f32,
    bob_y: f32,
}

fn compute_pose(mode: SkinAnimMode, t: f32) -> Pose {
    match mode {
        SkinAnimMode::Paused => Pose {
            head_yaw: 0.0,
            head_pitch: 0.0,
            right_arm_x: 0.0,
            right_arm_z: -0.04,
            left_arm_x: 0.0,
            left_arm_z: 0.04,
            right_leg_x: 0.0,
            left_leg_x: 0.0,
            cape_x: 0.14,
            bob_y: 0.0,
        },
        SkinAnimMode::Idle => {
            let breathe = (t * 2.1).sin();
            Pose {
                head_yaw: (t * 0.7).sin() * 0.06,
                head_pitch: (t * 1.1).sin() * 0.03,
                right_arm_x: breathe * 0.04,
                right_arm_z: -0.05 - breathe * 0.025,
                left_arm_x: -breathe * 0.04,
                left_arm_z: 0.05 + breathe * 0.025,
                right_leg_x: 0.0,
                left_leg_x: 0.0,
                cape_x: 0.14 + (t * 1.8).sin() * 0.04,
                bob_y: breathe * 0.15,
            }
        }
        SkinAnimMode::Walk => {
            let s = (t * 5.2).sin();
            let c = (t * 10.4).sin();
            Pose {
                head_yaw: s * 0.05,
                head_pitch: c * 0.03,
                right_arm_x: s * 0.62,
                right_arm_z: -0.04,
                left_arm_x: -s * 0.62,
                left_arm_z: 0.04,
                right_leg_x: -s * 0.58,
                left_leg_x: s * 0.58,
                cape_x: 0.28 + s.abs() * 0.10,
                bob_y: (1.0 - c.abs()) * 0.45,
            }
        }
    }
}

#[derive(Clone, Copy)]
struct ScreenVert {
    sx: f32,
    sy: f32,
    inv_z: f32,
    u_oz: f32,
    v_oz: f32,
}

#[allow(clippy::too_many_arguments)]
pub fn render_scene(
    buf_w: usize,
    buf_h: usize,
    skin: &RgbaImage,
    cape: Option<&RgbaImage>,
    is_slim: bool,
    show_layers: bool,
    show_cape: bool,
    yaw: f32,
    pitch: f32,
    zoom: f32,
    anim_mode: SkinAnimMode,
    anim_time: f32,
) -> Vec<u8> {
    let mut pixels = vec![0u8; buf_w * buf_h * 4];
    let mut zbuf = vec![0.0f32; buf_w * buf_h];

    // Subtle dark Zinc gradient backdrop + soft ground shadow
    let cx = buf_w as f32 * 0.5;
    let ground_cy = buf_h as f32 * 0.84;
    let shadow_rx = (buf_w as f32 * 0.20 * zoom).max(16.0);
    let shadow_ry = (shadow_rx * 0.26).max(6.0);

    for y in 0..buf_h {
        let fy = y as f32 / buf_h.max(1) as f32;
        let base_r = 11.0 + fy * 7.0;
        let base_g = 11.0 + fy * 7.0;
        let base_b = 15.0 + fy * 9.0;
        for x in 0..buf_w {
            let dx = (x as f32 - cx) / shadow_rx;
            let dy = (y as f32 - ground_cy) / shadow_ry;
            let d2 = dx * dx + dy * dy;
            let shadow = if d2 < 1.0 {
                1.0 - (1.0 - d2) * 0.42
            } else {
                1.0
            };
            let idx = (y * buf_w + x) * 4;
            pixels[idx] = (base_r * shadow) as u8;
            pixels[idx + 1] = (base_g * shadow) as u8;
            pixels[idx + 2] = (base_b * shadow) as u8;
            pixels[idx + 3] = 255;
        }
    }

    let pose = compute_pose(anim_mode, anim_time);
    let is_legacy_skin = skin.height() < skin.width();
    let skin_w = skin.width().max(1) as f32;
    let skin_h = skin.height().max(1) as f32;
    let uv_scale_x = skin_w / 64.0;
    let uv_scale_y = if is_legacy_skin {
        skin_h / 32.0
    } else {
        skin_h / 64.0
    };

    let arm_w = if is_slim { 3.0 } else { 4.0 };
    let arm_x = if is_slim { 5.5 } else { 6.0 };

    let mut parts: Vec<PartSpec<'_>> = Vec::with_capacity(14);

    // Base body parts
    parts.push(PartSpec {
        size: Vec3::new(8.0, 8.0, 8.0),
        center: Vec3::new(0.0, 28.0, 0.0),
        pivot: Vec3::new(0.0, 24.0, 0.0),
        local_rot: Vec3::new(pose.head_pitch, pose.head_yaw, 0.0),
        uv: BoxUv::standard(0.0, 0.0, 8.0, 8.0, 8.0),
        tex: skin,
        tex_w: 64.0,
        tex_h: if is_legacy_skin { 32.0 } else { 64.0 },
        alpha_cutout: false,
    });
    parts.push(PartSpec {
        size: Vec3::new(8.0, 12.0, 4.0),
        center: Vec3::new(0.0, 18.0, 0.0),
        pivot: Vec3::new(0.0, 24.0, 0.0),
        local_rot: Vec3::new(0.0, 0.0, 0.0),
        uv: BoxUv::standard(16.0, 16.0, 8.0, 12.0, 4.0),
        tex: skin,
        tex_w: 64.0,
        tex_h: if is_legacy_skin { 32.0 } else { 64.0 },
        alpha_cutout: false,
    });
    // Right Arm (-X)
    parts.push(PartSpec {
        size: Vec3::new(arm_w, 12.0, 4.0),
        center: Vec3::new(-arm_x, 18.0, 0.0),
        pivot: Vec3::new(-arm_x, 22.0, 0.0),
        local_rot: Vec3::new(pose.right_arm_x, 0.0, pose.right_arm_z),
        uv: BoxUv::standard(40.0, 16.0, arm_w, 12.0, 4.0),
        tex: skin,
        tex_w: 64.0,
        tex_h: if is_legacy_skin { 32.0 } else { 64.0 },
        alpha_cutout: false,
    });
    // Left Arm (+X)
    parts.push(PartSpec {
        size: Vec3::new(arm_w, 12.0, 4.0),
        center: Vec3::new(arm_x, 18.0, 0.0),
        pivot: Vec3::new(arm_x, 22.0, 0.0),
        local_rot: Vec3::new(pose.left_arm_x, 0.0, pose.left_arm_z),
        uv: if is_legacy_skin {
            BoxUv::mirrored_standard(40.0, 16.0, arm_w, 12.0, 4.0)
        } else {
            BoxUv::standard(32.0, 48.0, arm_w, 12.0, 4.0)
        },
        tex: skin,
        tex_w: 64.0,
        tex_h: if is_legacy_skin { 32.0 } else { 64.0 },
        alpha_cutout: false,
    });
    // Right Leg (-X)
    parts.push(PartSpec {
        size: Vec3::new(4.0, 12.0, 4.0),
        center: Vec3::new(-2.0, 6.0, 0.0),
        pivot: Vec3::new(-2.0, 12.0, 0.0),
        local_rot: Vec3::new(pose.right_leg_x, 0.0, 0.0),
        uv: BoxUv::standard(0.0, 16.0, 4.0, 12.0, 4.0),
        tex: skin,
        tex_w: 64.0,
        tex_h: if is_legacy_skin { 32.0 } else { 64.0 },
        alpha_cutout: false,
    });
    // Left Leg (+X)
    parts.push(PartSpec {
        size: Vec3::new(4.0, 12.0, 4.0),
        center: Vec3::new(2.0, 6.0, 0.0),
        pivot: Vec3::new(2.0, 12.0, 0.0),
        local_rot: Vec3::new(pose.left_leg_x, 0.0, 0.0),
        uv: if is_legacy_skin {
            BoxUv::mirrored_standard(0.0, 16.0, 4.0, 12.0, 4.0)
        } else {
            BoxUv::standard(16.0, 48.0, 4.0, 12.0, 4.0)
        },
        tex: skin,
        tex_w: 64.0,
        tex_h: if is_legacy_skin { 32.0 } else { 64.0 },
        alpha_cutout: false,
    });

    // Outer overlay layers
    if show_layers {
        // Hat
        parts.push(PartSpec {
            size: Vec3::new(9.0, 9.0, 9.0),
            center: Vec3::new(0.0, 28.0, 0.0),
            pivot: Vec3::new(0.0, 24.0, 0.0),
            local_rot: Vec3::new(pose.head_pitch, pose.head_yaw, 0.0),
            uv: BoxUv::standard(32.0, 0.0, 8.0, 8.0, 8.0),
            tex: skin,
            tex_w: 64.0,
            tex_h: if is_legacy_skin { 32.0 } else { 64.0 },
            alpha_cutout: true,
        });

        if !is_legacy_skin {
            // Jacket
            parts.push(PartSpec {
                size: Vec3::new(8.5, 12.5, 4.5),
                center: Vec3::new(0.0, 18.0, 0.0),
                pivot: Vec3::new(0.0, 24.0, 0.0),
                local_rot: Vec3::new(0.0, 0.0, 0.0),
                uv: BoxUv::standard(16.0, 32.0, 8.0, 12.0, 4.0),
                tex: skin,
                tex_w: 64.0,
                tex_h: 64.0,
                alpha_cutout: true,
            });
            // Right Sleeve
            parts.push(PartSpec {
                size: Vec3::new(arm_w + 0.5, 12.5, 4.5),
                center: Vec3::new(-arm_x, 18.0, 0.0),
                pivot: Vec3::new(-arm_x, 22.0, 0.0),
                local_rot: Vec3::new(pose.right_arm_x, 0.0, pose.right_arm_z),
                uv: BoxUv::standard(40.0, 32.0, arm_w, 12.0, 4.0),
                tex: skin,
                tex_w: 64.0,
                tex_h: 64.0,
                alpha_cutout: true,
            });
            // Left Sleeve
            parts.push(PartSpec {
                size: Vec3::new(arm_w + 0.5, 12.5, 4.5),
                center: Vec3::new(arm_x, 18.0, 0.0),
                pivot: Vec3::new(arm_x, 22.0, 0.0),
                local_rot: Vec3::new(pose.left_arm_x, 0.0, pose.left_arm_z),
                uv: BoxUv::standard(48.0, 48.0, arm_w, 12.0, 4.0),
                tex: skin,
                tex_w: 64.0,
                tex_h: 64.0,
                alpha_cutout: true,
            });
            // Right Pant
            parts.push(PartSpec {
                size: Vec3::new(4.5, 12.5, 4.5),
                center: Vec3::new(-2.0, 6.0, 0.0),
                pivot: Vec3::new(-2.0, 12.0, 0.0),
                local_rot: Vec3::new(pose.right_leg_x, 0.0, 0.0),
                uv: BoxUv::standard(0.0, 32.0, 4.0, 12.0, 4.0),
                tex: skin,
                tex_w: 64.0,
                tex_h: 64.0,
                alpha_cutout: true,
            });
            // Left Pant
            parts.push(PartSpec {
                size: Vec3::new(4.5, 12.5, 4.5),
                center: Vec3::new(2.0, 6.0, 0.0),
                pivot: Vec3::new(2.0, 12.0, 0.0),
                local_rot: Vec3::new(pose.left_leg_x, 0.0, 0.0),
                uv: BoxUv::standard(0.0, 48.0, 4.0, 12.0, 4.0),
                tex: skin,
                tex_w: 64.0,
                tex_h: 64.0,
                alpha_cutout: true,
            });
        }
    }

    // Cape (10x16x1)
    if show_cape && let Some(cape_img) = cape {
        let cw = cape_img.width().max(22) as f32;
        let ch = cape_img.height().max(17) as f32;
        let scale = (cw / 64.0).max(1.0);
        let cape_tex_w = cw / scale;
        let cape_tex_h = ch / scale;
        parts.push(PartSpec {
            size: Vec3::new(10.0, 16.0, 1.0),
            center: Vec3::new(0.0, 16.0, -2.5),
            pivot: Vec3::new(0.0, 24.0, -2.0),
            local_rot: Vec3::new(pose.cape_x, 0.0, 0.0),
            uv: BoxUv {
                top: FaceUv::new(1.0, 0.0, 10.0, 1.0),
                bottom: FaceUv::new(11.0, 0.0, 10.0, 1.0),
                left: FaceUv::new(0.0, 1.0, 1.0, 16.0),
                front: FaceUv::new(12.0, 1.0, 10.0, 16.0),
                right: FaceUv::new(11.0, 1.0, 1.0, 16.0),
                back: FaceUv::new(1.0, 1.0, 10.0, 16.0),
            },
            tex: cape_img,
            tex_w: cape_tex_w,
            tex_h: cape_tex_h,
            alpha_cutout: false,
        });
    }

    let cam_dist = 56.0 / zoom.clamp(0.5, 2.2);
    let focal = buf_h as f32 * 1.18;
    let center_y = 16.2;
    let light_dir = Vec3::new(0.35, 0.55, 0.75).normalize();
    let _ = (uv_scale_x, uv_scale_y);

    for part in &parts {
        let hx = part.size.x * 0.5;
        let hy = part.size.y * 0.5;
        let hz = part.size.z * 0.5;

        let faces: [([Vec3; 4], FaceUv); 6] = [
            // Front (+Z)
            (
                [
                    Vec3::new(-hx, hy, hz),
                    Vec3::new(-hx, -hy, hz),
                    Vec3::new(hx, -hy, hz),
                    Vec3::new(hx, hy, hz),
                ],
                part.uv.front,
            ),
            // Back (-Z)
            (
                [
                    Vec3::new(hx, hy, -hz),
                    Vec3::new(hx, -hy, -hz),
                    Vec3::new(-hx, -hy, -hz),
                    Vec3::new(-hx, hy, -hz),
                ],
                part.uv.back,
            ),
            // Right (+X)
            (
                [
                    Vec3::new(hx, hy, hz),
                    Vec3::new(hx, -hy, hz),
                    Vec3::new(hx, -hy, -hz),
                    Vec3::new(hx, hy, -hz),
                ],
                part.uv.right,
            ),
            // Left (-X)
            (
                [
                    Vec3::new(-hx, hy, -hz),
                    Vec3::new(-hx, -hy, -hz),
                    Vec3::new(-hx, -hy, hz),
                    Vec3::new(-hx, hy, hz),
                ],
                part.uv.left,
            ),
            // Top (+Y)
            (
                [
                    Vec3::new(-hx, hy, -hz),
                    Vec3::new(-hx, hy, hz),
                    Vec3::new(hx, hy, hz),
                    Vec3::new(hx, hy, -hz),
                ],
                part.uv.top,
            ),
            // Bottom (-Y)
            (
                [
                    Vec3::new(-hx, -hy, hz),
                    Vec3::new(-hx, -hy, -hz),
                    Vec3::new(hx, -hy, -hz),
                    Vec3::new(hx, -hy, hz),
                ],
                part.uv.bottom,
            ),
        ];

        for (corners, fuv) in &faces {
            let mut world = [Vec3::new(0.0, 0.0, 0.0); 4];
            for (i, c) in corners.iter().enumerate() {
                let mut p = c.add(part.center).sub(part.pivot);
                if part.local_rot.x != 0.0 {
                    p = p.rotate_x(part.local_rot.x);
                }
                if part.local_rot.y != 0.0 {
                    p = p.rotate_y(part.local_rot.y);
                }
                if part.local_rot.z != 0.0 {
                    p = p.rotate_z(part.local_rot.z);
                }
                p = p.add(part.pivot);
                p.y += pose.bob_y;

                // Model space centered around (0, center_y, 0), then camera orbit (yaw, pitch)
                let rel = Vec3::new(p.x, p.y - center_y, p.z);
                let cam_p = rel.rotate_y(yaw).rotate_x(pitch);
                world[i] = cam_p;
            }

            let normal = world[1].sub(world[0]).cross(world[2].sub(world[0])).normalize();
            let face_center = world[0].add(world[2]).scale(0.5);
            let to_cam = Vec3::new(-face_center.x, -face_center.y, cam_dist - face_center.z);
            if normal.dot(to_cam) <= 0.0 {
                continue;
            }

            let shade = 0.64 + 0.36 * normal.dot(light_dir).max(0.0);

            let (u0, u1) = if fuv.flip_u {
                ((fuv.u + fuv.w) / part.tex_w, fuv.u / part.tex_w)
            } else {
                (fuv.u / part.tex_w, (fuv.u + fuv.w) / part.tex_w)
            };
            let v0 = fuv.v / part.tex_h;
            let v1 = (fuv.v + fuv.h) / part.tex_h;
            let uvs = [(u0, v0), (u0, v1), (u1, v1), (u1, v0)];

            let mut sv = [ScreenVert {
                sx: 0.0,
                sy: 0.0,
                inv_z: 0.0,
                u_oz: 0.0,
                v_oz: 0.0,
            }; 4];
            let mut behind = false;
            for i in 0..4 {
                let depth = cam_dist - world[i].z;
                if depth <= 2.0 {
                    behind = true;
                    break;
                }
                let inv_z = 1.0 / depth;
                sv[i] = ScreenVert {
                    sx: buf_w as f32 * 0.5 + world[i].x * focal * inv_z,
                    sy: buf_h as f32 * 0.5 - world[i].y * focal * inv_z,
                    inv_z,
                    u_oz: uvs[i].0 * inv_z,
                    v_oz: uvs[i].1 * inv_z,
                };
            }
            if behind {
                continue;
            }

            rasterize_tri(
                &mut pixels,
                &mut zbuf,
                buf_w,
                buf_h,
                sv[0],
                sv[1],
                sv[2],
                part.tex,
                shade,
                part.alpha_cutout,
            );
            rasterize_tri(
                &mut pixels,
                &mut zbuf,
                buf_w,
                buf_h,
                sv[0],
                sv[2],
                sv[3],
                part.tex,
                shade,
                part.alpha_cutout,
            );
        }
    }

    pixels
}

#[allow(clippy::too_many_arguments)]
fn rasterize_tri(
    pixels: &mut [u8],
    zbuf: &mut [f32],
    buf_w: usize,
    buf_h: usize,
    v0: ScreenVert,
    v1: ScreenVert,
    v2: ScreenVert,
    tex: &RgbaImage,
    shade: f32,
    alpha_cutout: bool,
) {
    let min_x = v0.sx.min(v1.sx).min(v2.sx).floor().max(0.0) as i32;
    let max_x = v0.sx.max(v1.sx).max(v2.sx).ceil().min((buf_w - 1) as f32) as i32;
    let min_y = v0.sy.min(v1.sy).min(v2.sy).floor().max(0.0) as i32;
    let max_y = v0.sy.max(v1.sy).max(v2.sy).ceil().min((buf_h - 1) as f32) as i32;

    if min_x > max_x || min_y > max_y {
        return;
    }

    let area = edge_fn(v0.sx, v0.sy, v1.sx, v1.sy, v2.sx, v2.sy);
    if area.abs() < 1e-4 {
        return;
    }
    let inv_area = 1.0 / area;

    let tw = tex.width();
    let th = tex.height();
    let tw_f = tw as f32;
    let th_f = th as f32;

    for y in min_y..=max_y {
        let py = y as f32 + 0.5;
        for x in min_x..=max_x {
            let px = x as f32 + 0.5;
            let w0 = edge_fn(v1.sx, v1.sy, v2.sx, v2.sy, px, py) * inv_area;
            let w1 = edge_fn(v2.sx, v2.sy, v0.sx, v0.sy, px, py) * inv_area;
            let w2 = edge_fn(v0.sx, v0.sy, v1.sx, v1.sy, px, py) * inv_area;

            if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                continue;
            }

            let inv_z = w0 * v0.inv_z + w1 * v1.inv_z + w2 * v2.inv_z;
            if inv_z <= 0.0 {
                continue;
            }
            let pidx = y as usize * buf_w + x as usize;
            if inv_z <= zbuf[pidx] {
                continue;
            }

            let z = 1.0 / inv_z;
            let u = (w0 * v0.u_oz + w1 * v1.u_oz + w2 * v2.u_oz) * z;
            let v = (w0 * v0.v_oz + w1 * v1.v_oz + w2 * v2.v_oz) * z;

            let tx = ((u * tw_f).floor() as i32).clamp(0, tw as i32 - 1) as u32;
            let ty = ((v * th_f).floor() as i32).clamp(0, th as i32 - 1) as u32;
            let rgba = tex.get_pixel(tx, ty).0;

            if rgba[3] < (if alpha_cutout { 128 } else { 16 }) {
                continue;
            }

            zbuf[pidx] = inv_z;
            let off = pidx * 4;
            pixels[off] = (rgba[0] as f32 * shade).min(255.0) as u8;
            pixels[off + 1] = (rgba[1] as f32 * shade).min(255.0) as u8;
            pixels[off + 2] = (rgba[2] as f32 * shade).min(255.0) as u8;
            pixels[off + 3] = 255;
        }
    }
}

#[inline]
fn edge_fn(ax: f32, ay: f32, bx: f32, by: f32, cx: f32, cy: f32) -> f32 {
    (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
}

fn toggle_chip(ui: &mut egui::Ui, label: &str, active: bool) -> bool {
    let font = egui::FontId::proportional(11.5);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, FG);
    let size = Vec2::new(galley.size().x + 30.0, 26.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());

    let t = ui
        .ctx()
        .animate_bool_with_time(ui.id().with(("toggle_chip", label)), active, 0.12);
    let hov = if resp.hovered() && !active { 0.5 } else { 0.0 };

    let fill = lerp_color(
        lerp_color(Color32::TRANSPARENT, MUTED, hov),
        HOVER,
        t,
    );
    let stroke_col = lerp_color(BORDER, BORDER_HOVER, t.max(hov));
    let text_col = lerp_color(MUTED_FG, FG, t.max(hov));
    let dot_col = lerp_color(Color32::from_rgb(82, 82, 91), SUCCESS, t);

    let p = ui.painter();
    p.rect_filled(rect, 5.0, fill);
    p.rect_stroke(
        rect,
        5.0,
        Stroke::new(1.0_f32, stroke_col),
        egui::StrokeKind::Inside,
    );
    p.circle_filled(egui::pos2(rect.min.x + 11.0, rect.center().y), 3.0, dot_col);
    p.galley(
        egui::pos2(rect.min.x + 19.0, rect.center().y - galley.size().y * 0.5),
        galley,
        text_col,
    );

    resp.clicked()
}

#[allow(clippy::too_many_arguments)]
pub fn draw_skin_viewer(
    ui: &mut egui::Ui,
    state: &mut SkinViewerState,
    preview_label: &str,
    skin_bytes: Option<&[u8]>,
    cape_bytes: Option<&[u8]>,
    account_is_slim: Option<bool>,
    has_account: bool,
    has_custom_cape: bool,
) -> SkinViewerAction {
    state.ensure_skin_loaded(skin_bytes);
    state.ensure_cape_loaded(cape_bytes);
    let detected_slim =
        account_is_slim.unwrap_or_else(|| detect_slim_from_skin(&state.cached_skin));
    let is_slim = state.slim_override.unwrap_or(detected_slim);
    let mut action = SkinViewerAction::None;

    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());

        // Header row
        ui.horizontal(|ui| {
            ui.label(RichText::new("3D Preview").strong().size(13.0).color(FG));
            badge(ui, preview_label);

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(outline_button("Back")).clicked() {
                    state.yaw = PI - 0.35;
                    state.pitch = 0.10;
                    state.last_render_sig = 0;
                }
                if ui.add(outline_button("Front")).clicked() {
                    state.yaw = 0.35;
                    state.pitch = 0.10;
                    state.last_render_sig = 0;
                }
            });
        });

        ui.add_space(6.0);

        // Advance animation / auto-rotate clock
        let now = ui.ctx().input(|i| i.time);
        let dt = state
            .last_frame_time
            .map(|prev| (now - prev).clamp(0.0, 0.05) as f32)
            .unwrap_or(0.0);
        state.last_frame_time = Some(now);

        let animating = state.anim_mode != SkinAnimMode::Paused || state.auto_rotate;
        if state.anim_mode != SkinAnimMode::Paused {
            state.anim_time += dt;
        }
        if state.auto_rotate {
            state.yaw = (state.yaw + dt * 0.9) % (PI * 2.0);
        }
        if animating {
            ui.ctx().request_repaint();
        }

        // Interactive 3D Canvas (responsive height, native HiDPI resolution)
        let canvas_w = ui.available_width().max(180.0);
        let canvas_h = (ui.available_height() - 110.0).clamp(320.0, 480.0);
        let (rect, resp) =
            ui.allocate_exact_size(Vec2::new(canvas_w, canvas_h), Sense::click_and_drag());

        if resp.dragged() {
            let delta = resp.drag_delta();
            state.yaw += delta.x * 0.012;
            state.pitch = (state.pitch + delta.y * 0.010).clamp(-1.25, 1.25);
        }
        if resp.double_clicked() {
            state.reset_camera();
        }
        if resp.hovered() {
            let scroll_y = ui.ctx().input(|i| i.smooth_scroll_delta.y);
            if scroll_y.abs() > 0.1 {
                state.zoom = (state.zoom + scroll_y * 0.0025).clamp(0.65, 1.80);
            }
        }

        // Render at native physical pixel resolution (up to 1280x900) for crisp edges
        let ppp = ui.ctx().pixels_per_point().clamp(1.0, 2.0);
        let buf_w = ((canvas_w * ppp).round() as usize).clamp(128, 1280);
        let buf_h = ((canvas_h * ppp).round() as usize).clamp(128, 900);

        // Signature check to skip redundant software rasterization when static
        let mut sig_h = DefaultHasher::new();
        buf_w.hash(&mut sig_h);
        buf_h.hash(&mut sig_h);
        state.cached_skin_key.hash(&mut sig_h);
        state.cached_cape_key.hash(&mut sig_h);
        is_slim.hash(&mut sig_h);
        state.show_layers.hash(&mut sig_h);
        state.show_cape.hash(&mut sig_h);
        state.yaw.to_bits().hash(&mut sig_h);
        state.pitch.to_bits().hash(&mut sig_h);
        state.zoom.to_bits().hash(&mut sig_h);
        (state.anim_mode as u8).hash(&mut sig_h);
        if state.anim_mode != SkinAnimMode::Paused {
            ((state.anim_time * 60.0) as u32).hash(&mut sig_h);
        }
        let sig = sig_h.finish();

        if sig != state.last_render_sig || state.framebuffer_tex.is_none() {
            let rgba = render_scene(
                buf_w,
                buf_h,
                &state.cached_skin,
                state.cached_cape.as_ref(),
                is_slim,
                state.show_layers,
                state.show_cape,
                state.yaw,
                state.pitch,
                state.zoom,
                state.anim_mode,
                state.anim_time,
            );
            let color_img = ColorImage::from_rgba_unmultiplied([buf_w, buf_h], &rgba);
            if let Some(tex) = &mut state.framebuffer_tex {
                tex.set(color_img, TextureOptions::LINEAR);
            } else {
                state.framebuffer_tex = Some(ui.ctx().load_texture(
                    "skin_viewer_3d_fb",
                    color_img,
                    TextureOptions::LINEAR,
                ));
            }
            state.last_render_sig = sig;
        }

        if let Some(tex) = &state.framebuffer_tex {
            ui.painter().image(
                tex.id(),
                rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        ui.painter().rect_stroke(
            rect,
            6.0,
            Stroke::new(1.0_f32, if resp.hovered() { HOVER } else { BORDER }),
            egui::StrokeKind::Inside,
        );

        ui.add_space(8.0);

        // Controls Row 1: Animation mode + Spin
        ui.horizontal(|ui| {
            segmented_tabs(
                ui,
                &mut state.anim_mode,
                &[
                    (SkinAnimMode::Idle, "Idle"),
                    (SkinAnimMode::Walk, "Walk"),
                    (SkinAnimMode::Paused, "Pause"),
                ],
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if toggle_chip(ui, "Spin", state.auto_rotate) {
                    state.auto_rotate = !state.auto_rotate;
                }
            });
        });

        ui.add_space(4.0);

        // Controls Row 2: Model, Layers, Cape + Cape file picker on right
        ui.horizontal(|ui| {
            let model_label = if is_slim { "Model: Slim" } else { "Model: Classic" };
            if ui
                .add(
                    egui::Button::new(RichText::new(model_label).size(11.5).color(FG))
                        .fill(MUTED)
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .corner_radius(5.0)
                        .min_size(Vec2::new(0.0, 26.0)),
                )
                .clicked()
            {
                state.slim_override = Some(!is_slim);
            }
            if toggle_chip(ui, "Layers", state.show_layers) {
                state.show_layers = !state.show_layers;
            }
            if toggle_chip(ui, "Cape", state.show_cape && state.cached_cape.is_some()) {
                state.show_cape = !state.show_cape;
            }

            if has_account {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if has_custom_cape && ui.add(outline_button("Clear")).clicked() {
                        action = SkinViewerAction::ClearCape;
                    }
                    if ui.add(outline_button("Cape...")).clicked()
                        && let Some(path) = rfd::FileDialog::new()
                            .add_filter("PNG Image", &["png"])
                            .pick_file()
                    {
                        action = SkinViewerAction::PickCape(path);
                    }
                });
            }
        });

        ui.add_space(4.0);
        ui.label(
            RichText::new("Drag to rotate · Scroll to zoom · Double-click to reset")
                .size(11.0)
                .color(MUTED_FG),
        );
    });

    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn test_default_steve_skin_dimensions() {
        let img = default_steve_skin();
        assert_eq!(img.dimensions(), (64, 64));
        assert!(!detect_slim_from_skin(&img), "Classic Steve must not be detected as slim");

        let mut slim = RgbaImage::from_pixel(64, 64, Rgba([200, 150, 120, 255]));
        for y in 20..32 {
            for x in 54..56 {
                slim.put_pixel(x, y, Rgba([0, 0, 0, 0]));
            }
        }
        assert!(detect_slim_from_skin(&slim), "Slim skin must be auto-detected");
    }

    #[test]
    fn test_render_scene_with_cape_back_view() {
        let skin = default_steve_skin();
        let mut cape = RgbaImage::new(64, 32);
        for y in 1..17 {
            for x in 1..11 {
                cape.put_pixel(x, y, Rgba([240, 20, 20, 255]));
            }
        }
        let rgba = render_scene(
            180,
            220,
            &skin,
            Some(&cape),
            false,
            true,
            true,
            PI,
            0.05,
            1.0,
            SkinAnimMode::Paused,
            0.0,
        );
        assert_eq!(rgba.len(), 180 * 220 * 4);
        let has_red_cape = rgba
            .chunks_exact(4)
            .any(|px| px[0] > 140 && px[1] < 40 && px[2] < 40);
        assert!(has_red_cape, "Back view must render red cape pixels");
    }

    #[test]
    fn test_render_scene_legacy_skin_and_small_cape() {
        let legacy_skin = RgbaImage::from_pixel(64, 32, Rgba([100, 180, 120, 255]));
        let small_cape = RgbaImage::from_pixel(22, 17, Rgba([40, 90, 220, 255]));
        let rgba = render_scene(
            120,
            140,
            &legacy_skin,
            Some(&small_cape),
            true,
            true,
            true,
            PI - 0.2,
            0.1,
            1.0,
            SkinAnimMode::Walk,
            1.2,
        );
        assert_eq!(rgba.len(), 120 * 140 * 4);
    }
}
