use crate::fonts::FontInfo;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrackKind {
    Video,
    Audio,
}

fn default_duck_db() -> f64 {
    -12.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub id: String,
    pub kind: TrackKind,
    pub name: String,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub solo: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub gain_db: f64,
    /// Audio ducking: automatically lower this track when `duck_under` track (track ID) has voice/sound
    #[serde(default)]
    pub duck_under: Option<String>,
    #[serde(default = "default_duck_db")]
    pub duck_db: f64,
}

impl Track {
    pub fn new(kind: TrackKind, name: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            kind,
            name: name.into(),
            hidden: false,
            muted: false,
            solo: false,
            locked: false,
            gain_db: 0.0,
            duck_under: None,
            duck_db: -12.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    Video,
    Audio,
    Image,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaAsset {
    pub id: String,
    pub name: String,
    pub path: String,
    pub kind: MediaKind,
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub has_audio: bool,
    #[serde(default)]
    pub audio_sample_rate: u32,
    #[serde(default)]
    pub codec: String,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub thumb_path: Option<String>,
    #[serde(default)]
    pub waveform: Vec<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ClipKind {
    Video,
    Audio,
    Image,
    Text,
    Solid,
}

impl ClipKind {
    pub fn track_kind(self) -> TrackKind {
        match self {
            ClipKind::Audio => TrackKind::Audio,
            _ => TrackKind::Video,
        }
    }
    pub fn uses_source(self) -> bool {
        matches!(self, ClipKind::Video | ClipKind::Audio)
    }
}

fn default_one() -> f64 {
    1.0
}
fn default_true() -> bool {
    true
}
fn default_half() -> f64 {
    0.5
}
fn default_ease() -> f64 {
    0.45
}
fn default_font_size() -> f64 {
    64.0
}
fn default_caption_font_size() -> f64 {
    54.0
}
fn default_caption_y() -> f64 {
    0.86
}
fn default_bg_opacity() -> f64 {
    0.65
}
fn default_white() -> String {
    "#FFFFFF".to_string()
}
fn default_black() -> String {
    "#000000".to_string()
}
fn default_amber() -> String {
    "#f59e0b".to_string()
}
fn default_corner_radius() -> f64 {
    28.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ColorGrade {
    #[serde(default)]
    pub look: Option<String>,
    #[serde(default = "default_one")]
    pub look_intensity: f64,
    #[serde(default)]
    pub exposure: f64, // -2.0 .. 2.0
    #[serde(default)]
    pub contrast: f64, // -50.0 .. 50.0
    #[serde(default)]
    pub saturation: f64, // -100.0 .. 100.0
    #[serde(default)]
    pub temperature: f64, // -50.0 .. 50.0
    #[serde(default)]
    pub tint: f64, // -50.0 .. 50.0
    #[serde(default = "default_true")]
    pub enabled: bool,
}

impl Default for ColorGrade {
    fn default() -> Self {
        Self {
            look: None,
            look_intensity: 1.0,
            exposure: 0.0,
            contrast: 0.0,
            saturation: 0.0,
            temperature: 0.0,
            tint: 0.0,
            enabled: true,
        }
    }
}

/// Smooth zoom-in / hold / zoom-out motion on a visual clip (ideal for screen recordings & tutorials)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZoomMove {
    pub id: String,
    /// Seconds relative to clip start
    pub start: f64,
    /// Total duration including ease-in, hold, and ease-out
    pub duration: f64,
    #[serde(default = "default_ease")]
    pub ease: f64,
    /// Target zoom scale (e.g. 1.8 = 180%)
    pub scale: f64,
    /// Horizontal focus point in [0.0, 1.0] (0=left, 0.5=center, 1=right)
    #[serde(default = "default_half")]
    pub focus_x: f64,
    /// Vertical focus point in [0.0, 1.0] (0=top, 0.5=center, 1=bottom)
    #[serde(default = "default_half")]
    pub focus_y: f64,
}

/// Subject coordinates in the original media, not the cropped frame.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Reframe {
    pub x: f64,
    pub y: f64,
    pub protect: bool,
}

/// Static spatial transform (PiP scale/position/rotation) + animated zoom keyframes
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipTransform {
    #[serde(default = "default_one")]
    pub scale: f64, // 0.1 .. 4.0
    #[serde(default)]
    pub x: f64, // -1.0 .. 1.0 (fraction of canvas width)
    #[serde(default)]
    pub y: f64, // -1.0 .. 1.0 (fraction of canvas height)
    #[serde(default)]
    pub rotation: f64, // degrees -180 .. 180
    #[serde(default)]
    pub zoom_moves: Vec<ZoomMove>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reframe: Option<Reframe>,
}

impl Default for ClipTransform {
    fn default() -> Self {
        Self {
            scale: 1.0,
            x: 0.0,
            y: 0.0,
            rotation: 0.0,
            zoom_moves: Vec::new(),
            reframe: None,
        }
    }
}

impl ClipTransform {
    pub fn is_identity(&self) -> bool {
        (self.scale - 1.0).abs() < 1e-4
            && self.x.abs() < 1e-4
            && self.y.abs() < 1e-4
            && self.rotation.abs() < 1e-4
            && self.zoom_moves.is_empty()
            && self.reframe.is_none()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MaskShape {
    Rect,
    Rounded,
    Circle,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipMask {
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub shape: MaskShape,
    #[serde(default = "default_corner_radius")]
    pub corner_radius: f64,
    #[serde(default)]
    pub border_width: f64,
    #[serde(default = "default_amber")]
    pub border_color: String,
    #[serde(default = "default_true")]
    pub shadow: bool,
}

impl Default for ClipMask {
    fn default() -> Self {
        Self {
            enabled: true,
            shape: MaskShape::Rounded,
            corner_radius: 28.0,
            border_width: 0.0,
            border_color: "#f59e0b".to_string(),
            shadow: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TransitionKind {
    Dissolve,
    Fade,
    DipToBlack,
    FadeWhite,
    FadeGrays,
    Wipe,
    WipeRight,
    WipeUp,
    WipeDown,
    DiagTl,
    SlideLeft,
    SlideRight,
    SlideUp,
    SlideDown,
    SmoothLeft,
    SmoothRight,
    CircleOpen,
    CircleClose,
    Radial,
    HorzOpen,
    VertOpen,
    ZoomIn,
    Pixelize,
    HBlur,
    SqueezeH,
    HlSlice,
}

impl TransitionKind {
    pub fn xfade_name(self) -> &'static str {
        match self {
            TransitionKind::Dissolve => "dissolve",
            TransitionKind::Fade => "fade",
            TransitionKind::DipToBlack => "fadeblack",
            TransitionKind::FadeWhite => "fadewhite",
            TransitionKind::FadeGrays => "fadegrays",
            TransitionKind::Wipe => "wipeleft",
            TransitionKind::WipeRight => "wiperight",
            TransitionKind::WipeUp => "wipeup",
            TransitionKind::WipeDown => "wipedown",
            TransitionKind::DiagTl => "diagtl",
            TransitionKind::SlideLeft => "slideleft",
            TransitionKind::SlideRight => "slideright",
            TransitionKind::SlideUp => "slideup",
            TransitionKind::SlideDown => "slidedown",
            TransitionKind::SmoothLeft => "smoothleft",
            TransitionKind::SmoothRight => "smoothright",
            TransitionKind::CircleOpen => "circleopen",
            TransitionKind::CircleClose => "circleclose",
            TransitionKind::Radial => "radial",
            TransitionKind::HorzOpen => "horzopen",
            TransitionKind::VertOpen => "vertopen",
            TransitionKind::ZoomIn => "zoomin",
            TransitionKind::Pixelize => "pixelize",
            TransitionKind::HBlur => "hblur",
            TransitionKind::SqueezeH => "squeezeh",
            TransitionKind::HlSlice => "hlslice",
        }
    }

    pub fn parse_loose(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().replace(['_', '-'], "").as_str() {
            "dissolve" => Some(Self::Dissolve),
            "fade" => Some(Self::Fade),
            "diptoblack" | "fadeblack" => Some(Self::DipToBlack),
            "fadewhite" | "flash" | "diptowhite" => Some(Self::FadeWhite),
            "fadegrays" => Some(Self::FadeGrays),
            "wipe" | "wipeleft" => Some(Self::Wipe),
            "wiperight" => Some(Self::WipeRight),
            "wipeup" => Some(Self::WipeUp),
            "wipedown" => Some(Self::WipeDown),
            "diagtl" | "diagonal" => Some(Self::DiagTl),
            "slideleft" => Some(Self::SlideLeft),
            "slideright" => Some(Self::SlideRight),
            "slideup" => Some(Self::SlideUp),
            "slidedown" => Some(Self::SlideDown),
            "smoothleft" => Some(Self::SmoothLeft),
            "smoothright" => Some(Self::SmoothRight),
            "circleopen" => Some(Self::CircleOpen),
            "circleclose" => Some(Self::CircleClose),
            "radial" => Some(Self::Radial),
            "horzopen" => Some(Self::HorzOpen),
            "vertopen" => Some(Self::VertOpen),
            "zoomin" => Some(Self::ZoomIn),
            "pixelize" => Some(Self::Pixelize),
            "hblur" | "blur" => Some(Self::HBlur),
            "squeezeh" | "squeeze" => Some(Self::SqueezeH),
            "hlslice" | "slice" => Some(Self::HlSlice),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransitionPresetInfo {
    pub id: TransitionKind,
    pub name: String,
    pub category: String,
}

pub fn transition_catalog() -> Vec<TransitionPresetInfo> {
    vec![
        TransitionPresetInfo { id: TransitionKind::Dissolve, name: "叠化 Dissolve".into(), category: "基础淡变".into() },
        TransitionPresetInfo { id: TransitionKind::Fade, name: "交叉淡化 Fade".into(), category: "基础淡变".into() },
        TransitionPresetInfo { id: TransitionKind::DipToBlack, name: "黑场过渡".into(), category: "基础淡变".into() },
        TransitionPresetInfo { id: TransitionKind::FadeWhite, name: "闪白过渡".into(), category: "基础淡变".into() },
        TransitionPresetInfo { id: TransitionKind::FadeGrays, name: "灰度淡化".into(), category: "基础淡变".into() },
        TransitionPresetInfo { id: TransitionKind::Wipe, name: "向左擦除".into(), category: "擦除划像".into() },
        TransitionPresetInfo { id: TransitionKind::WipeRight, name: "向右擦除".into(), category: "擦除划像".into() },
        TransitionPresetInfo { id: TransitionKind::WipeUp, name: "向上擦除".into(), category: "擦除划像".into() },
        TransitionPresetInfo { id: TransitionKind::WipeDown, name: "向下擦除".into(), category: "擦除划像".into() },
        TransitionPresetInfo { id: TransitionKind::DiagTl, name: "斜切展开".into(), category: "擦除划像".into() },
        TransitionPresetInfo { id: TransitionKind::SlideLeft, name: "向左推入".into(), category: "滑动推进".into() },
        TransitionPresetInfo { id: TransitionKind::SlideRight, name: "向右推入".into(), category: "滑动推进".into() },
        TransitionPresetInfo { id: TransitionKind::SlideUp, name: "向上推入".into(), category: "滑动推进".into() },
        TransitionPresetInfo { id: TransitionKind::SlideDown, name: "向下推入".into(), category: "滑动推进".into() },
        TransitionPresetInfo { id: TransitionKind::SmoothLeft, name: "丝滑左移".into(), category: "滑动推进".into() },
        TransitionPresetInfo { id: TransitionKind::SmoothRight, name: "丝滑右移".into(), category: "滑动推进".into() },
        TransitionPresetInfo { id: TransitionKind::CircleOpen, name: "圆形展开".into(), category: "几何镜头".into() },
        TransitionPresetInfo { id: TransitionKind::CircleClose, name: "圆形闭合".into(), category: "几何镜头".into() },
        TransitionPresetInfo { id: TransitionKind::Radial, name: "雷达旋转".into(), category: "几何镜头".into() },
        TransitionPresetInfo { id: TransitionKind::HorzOpen, name: "左右拉开".into(), category: "几何镜头".into() },
        TransitionPresetInfo { id: TransitionKind::VertOpen, name: "上下拉开".into(), category: "几何镜头".into() },
        TransitionPresetInfo { id: TransitionKind::ZoomIn, name: "放大切换".into(), category: "创意特效".into() },
        TransitionPresetInfo { id: TransitionKind::Pixelize, name: "像素化过渡".into(), category: "创意特效".into() },
        TransitionPresetInfo { id: TransitionKind::HBlur, name: "动感模糊".into(), category: "创意特效".into() },
        TransitionPresetInfo { id: TransitionKind::SqueezeH, name: "横向挤压".into(), category: "创意特效".into() },
        TransitionPresetInfo { id: TransitionKind::HlSlice, name: "百叶窗切片".into(), category: "创意特效".into() },
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum MotionPreset {
    #[default]
    None,
    KenBurnsIn,
    KenBurnsOut,
    PanLeft,
    PanRight,
    PanUp,
    PanDown,
    Handheld,
    ShakeImpact,
    Heartbeat,
    Float,
    PunchZoomIn,
    WhipZoomOut,
    DutchTilt,
    DramaticPush,
    VigPulse,
}

impl MotionPreset {
    pub fn parse_loose(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().replace(['_', '-'], "").as_str() {
            "none" | "off" => Some(Self::None),
            "kenburnsin" | "zoomin" | "slowzoomin" => Some(Self::KenBurnsIn),
            "kenburnsout" | "zoomout" | "slowzoomout" => Some(Self::KenBurnsOut),
            "panleft" => Some(Self::PanLeft),
            "panright" => Some(Self::PanRight),
            "panup" => Some(Self::PanUp),
            "pandown" => Some(Self::PanDown),
            "handheld" | "vlog" => Some(Self::Handheld),
            "shakeimpact" | "shake" | "impact" => Some(Self::ShakeImpact),
            "heartbeat" | "pulse" => Some(Self::Heartbeat),
            "float" | "drift" => Some(Self::Float),
            "punchzoomin" | "punch" => Some(Self::PunchZoomIn),
            "whipzoomout" | "whip" => Some(Self::WhipZoomOut),
            "dutchtilt" | "tilt" => Some(Self::DutchTilt),
            "dramaticpush" | "push" => Some(Self::DramaticPush),
            "vigpulse" | "vignette" => Some(Self::VigPulse),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipMotion {
    pub preset: MotionPreset,
    #[serde(default = "default_one")]
    pub intensity: f64, // 0.2 .. 2.0
    #[serde(default = "default_one")]
    pub speed: f64, // 0.5 .. 2.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MotionPresetInfo {
    pub id: MotionPreset,
    pub name: String,
    pub category: String,
    pub description: String,
}

pub fn motion_catalog() -> Vec<MotionPresetInfo> {
    vec![
        MotionPresetInfo { id: MotionPreset::KenBurnsIn, name: "缓慢推近".into(), category: "推拉摇移".into(), description: "经典 Ken Burns 缓推放大 (1.0x→1.18x)".into() },
        MotionPresetInfo { id: MotionPreset::KenBurnsOut, name: "缓慢拉远".into(), category: "推拉摇移".into(), description: "电影感缓拉展示全景 (1.18x→1.0x)".into() },
        MotionPresetInfo { id: MotionPreset::DramaticPush, name: "纪录片深推".into(), category: "推拉摇移".into(), description: "深度缓慢聚焦推进 (1.0x→1.32x)".into() },
        MotionPresetInfo { id: MotionPreset::PanLeft, name: "电影左摇".into(), category: "推拉摇移".into(), description: "镜头平稳从右向左横移".into() },
        MotionPresetInfo { id: MotionPreset::PanRight, name: "电影右摇".into(), category: "推拉摇移".into(), description: "镜头平稳从左向右横移".into() },
        MotionPresetInfo { id: MotionPreset::PanUp, name: "缓慢上摇".into(), category: "推拉摇移".into(), description: "仰拍视角平稳上移".into() },
        MotionPresetInfo { id: MotionPreset::PanDown, name: "缓慢下摇".into(), category: "推拉摇移".into(), description: "俯拍视角平稳下移".into() },
        MotionPresetInfo { id: MotionPreset::Handheld, name: "手持呼吸感".into(), category: "真实动感".into(), description: "模拟真实 Vlog 手持微晃与自然呼吸".into() },
        MotionPresetInfo { id: MotionPreset::Float, name: "柔和悬浮".into(), category: "真实动感".into(), description: "8字形微飘悬浮，适合图片/UI卡片展示".into() },
        MotionPresetInfo { id: MotionPreset::DutchTilt, name: "荷式微旋".into(), category: "真实动感".into(), description: "缓慢倾斜旋转增强电影张力".into() },
        MotionPresetInfo { id: MotionPreset::PunchZoomIn, name: "急推冲击".into(), category: "高燃节奏".into(), description: "开头 0.35s 急速推近强调重点".into() },
        MotionPresetInfo { id: MotionPreset::WhipZoomOut, name: "急拉回弹".into(), category: "高燃节奏".into(), description: "开头从 1.45x 急速拉回定格".into() },
        MotionPresetInfo { id: MotionPreset::ShakeImpact, name: "重击震动".into(), category: "高燃节奏".into(), description: "开头 0.45s 强冲击抖动，配合 Boom 音效".into() },
        MotionPresetInfo { id: MotionPreset::Heartbeat, name: "心跳律动".into(), category: "高燃节奏".into(), description: "随节拍轻柔缩放脉冲".into() },
        MotionPresetInfo { id: MotionPreset::VigPulse, name: "暗角聚焦推".into(), category: "氛围电影".into(), description: "电影四周柔暗角 + 缓缓推近".into() },
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Transition {
    pub kind: TransitionKind,
    pub duration: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum TextAnimation {
    #[default]
    None,
    Fade,
    Pop,
    SlideUp,
    SlideLeft,
    Typewriter,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextStyle {
    pub text: String,
    #[serde(default = "default_font_size")]
    pub font_size: f64,
    #[serde(default = "default_white")]
    pub color: String,
    #[serde(default = "default_half")]
    pub x: f64,
    #[serde(default = "default_half")]
    pub y: f64,
    #[serde(default = "default_true")]
    pub bold: bool,
    #[serde(default = "default_true")]
    pub outline: bool,
    #[serde(default = "default_true")]
    pub shadow: bool,
    #[serde(default)]
    pub animation: TextAnimation,
    #[serde(default)]
    pub bg_box: bool,
    #[serde(default = "default_black")]
    pub bg_color: String,
    #[serde(default)]
    pub font_id: Option<String>,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            text: "Title".to_string(),
            font_size: 64.0,
            color: "#FFFFFF".to_string(),
            x: 0.5,
            y: 0.5,
            bold: true,
            outline: true,
            shadow: true,
            animation: TextAnimation::SlideUp,
            bg_box: false,
            bg_color: "#000000".to_string(),
            font_id: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptionItem {
    pub id: String,
    pub start: f64,
    pub end: f64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptionStyle {
    #[serde(default = "default_caption_font_size")]
    pub font_size: f64,
    #[serde(default = "default_white")]
    pub color: String,
    #[serde(default = "default_black")]
    pub bg_color: String,
    #[serde(default = "default_bg_opacity")]
    pub bg_opacity: f64,
    #[serde(default = "default_caption_y")]
    pub y: f64,
    #[serde(default = "default_true")]
    pub outline: bool,
    #[serde(default)]
    pub animation: TextAnimation,
    #[serde(default)]
    pub font_id: Option<String>,
}

impl Default for CaptionStyle {
    fn default() -> Self {
        Self {
            font_size: 54.0,
            color: "#FFFFFF".to_string(),
            bg_color: "#000000".to_string(),
            bg_opacity: 0.65,
            y: 0.86,
            outline: true,
            animation: TextAnimation::Fade,
            font_id: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Clip {
    pub id: String,
    pub track_id: String,
    pub kind: ClipKind,
    #[serde(default)]
    pub asset_id: Option<String>,
    /// Editable source for a generated video. asset_id remains the playable proxy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene_id: Option<String>,
    pub name: String,
    pub start: f64,
    pub duration: f64,
    #[serde(default)]
    pub source_start: f64,
    #[serde(default = "default_one")]
    pub speed: f64,
    #[serde(default)]
    pub gain_db: f64,
    #[serde(default)]
    pub fade_in: f64,
    #[serde(default)]
    pub fade_out: f64,
    #[serde(default)]
    pub link_id: Option<String>,
    #[serde(default)]
    pub grade: Option<ColorGrade>,
    #[serde(default)]
    pub transform: Option<ClipTransform>,
    #[serde(default)]
    pub motion: Option<ClipMotion>,
    #[serde(default)]
    pub mask: Option<ClipMask>,
    #[serde(default)]
    pub transition_in: Option<Transition>,
    #[serde(default)]
    pub text: Option<TextStyle>,
    #[serde(default)]
    pub color: Option<String>,
}

impl Clip {
    pub fn end(&self) -> f64 {
        self.start + self.duration
    }

    pub fn clamp_fades(&mut self) {
        self.fade_in = self.fade_in.clamp(0.0, self.duration);
        self.fade_out = self
            .fade_out
            .clamp(0.0, (self.duration - self.fade_in).max(0.0));
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Marker {
    pub id: String,
    pub time: f64,
    pub label: String,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub tracks: Vec<Track>,
    pub clips: Vec<Clip>,
    pub assets: Vec<MediaAsset>,
    /// Keep unsupported scene versions intact when editing unrelated clips.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion_scenes: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beats: Vec<crate::beat_edit::Beat>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beat_edits: Vec<crate::beat_edit::Render>,
    #[serde(default)]
    pub markers: Vec<Marker>,
    #[serde(default)]
    pub captions: Vec<CaptionItem>,
    #[serde(default)]
    pub caption_style: CaptionStyle,
    #[serde(default)]
    pub captions_hidden: bool,
    #[serde(default)]
    pub in_point: Option<f64>,
    #[serde(default)]
    pub out_point: Option<f64>,
    #[serde(default)]
    pub file_path: Option<String>,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            name: "Untitled Cut".to_string(),
            width: 1920,
            height: 1080,
            fps: 30.0,
            tracks: vec![
                Track::new(TrackKind::Video, "V1"),
                Track::new(TrackKind::Video, "V2"),
                Track::new(TrackKind::Audio, "A1"),
                Track::new(TrackKind::Audio, "A2"),
            ],
            clips: Vec::new(),
            assets: Vec::new(),
            motion_scenes: None,
            beats: Vec::new(),
            beat_edits: Vec::new(),
            markers: Vec::new(),
            captions: Vec::new(),
            caption_style: CaptionStyle::default(),
            captions_hidden: false,
            in_point: None,
            out_point: None,
            file_path: None,
        }
    }
}

impl Project {
    pub fn duration(&self) -> f64 {
        let clip_max = self.clips.iter().map(|c| c.end()).fold(0.0_f64, f64::max);
        let cap_max = self.captions.iter().map(|c| c.end).fold(0.0_f64, f64::max);
        clip_max.max(cap_max)
    }

    pub fn track_by_ref(&self, track_ref: &str) -> Option<&Track> {
        self.tracks
            .iter()
            .find(|t| t.id == track_ref || t.name.eq_ignore_ascii_case(track_ref))
    }

    pub fn default_track(&self, kind: TrackKind) -> Option<&Track> {
        self.tracks.iter().find(|t| t.kind == kind)
    }

    pub fn asset(&self, id: &str) -> Option<&MediaAsset> {
        self.assets.iter().find(|a| a.id == id)
    }

    pub fn track_end(&self, track_id: &str) -> f64 {
        self.clips
            .iter()
            .filter(|c| c.track_id == track_id)
            .map(|c| c.end())
            .fold(0.0_f64, f64::max)
    }

    pub fn is_track_audible(&self, track: &Track) -> bool {
        if track.muted {
            return false;
        }
        let any_solo = self
            .tracks
            .iter()
            .any(|t| t.kind == TrackKind::Audio && t.solo);
        if any_solo {
            track.solo
        } else {
            true
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceInfo {
    pub id: String,
    pub name: String,
    pub language: String,
    pub gender: String,
    pub engine: String, // "windows-onecore" | "windows-sapi" | "openai"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TtsRequest {
    pub text: String,
    #[serde(default)]
    pub voice: Option<String>,
    /// Speaking rate multiplier: 0.6 .. 1.8 (default 1.0)
    #[serde(default = "default_one")]
    pub rate: f64,
    /// Timeline insertion time (None = end of target track or playhead)
    #[serde(default)]
    pub start: Option<f64>,
    #[serde(default)]
    pub track: Option<String>,
    /// Also create a matching caption item on the CC subtitle track
    #[serde(default = "default_true")]
    pub add_caption: bool,
    /// Optional OpenAI-compatible TTS endpoint (e.g. local CosyVoice / Kokoro / OpenAI)
    #[serde(default)]
    pub api_endpoint: Option<String>,
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub api_model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SilenceSpan {
    pub start: f64,
    pub end: f64,
    pub duration: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportRequest {
    pub output_path: String,
    #[serde(default = "default_shape")]
    pub shape: String,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub fps: Option<f64>,
    #[serde(default)]
    pub format: Option<String>,
    #[serde(default = "default_codec")]
    pub codec: String,
    #[serde(default = "default_quality")]
    pub quality: String,
    #[serde(default)]
    pub loudness_lufs: Option<f64>,
    #[serde(default)]
    pub range_only: bool,
    #[serde(default = "default_true")]
    pub include_audio: bool,
    #[serde(default = "default_true")]
    pub burn_captions: bool,
}

fn default_shape() -> String {
    "original".to_string()
}
fn default_codec() -> String {
    "h264_nvenc".to_string()
}
fn default_quality() -> String {
    "high".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportJobStatus {
    pub id: String,
    pub output_path: String,
    pub state: String,
    pub progress: f64,
    pub encoder_used: String,
    pub message: Option<String>,
    pub elapsed_secs: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpLogEntry {
    pub id: String,
    pub timestamp: DateTime<Utc>,
    pub tool: String,
    pub summary: String,
    pub ok: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeInfo {
    pub ffmpeg_path: Option<String>,
    pub ffprobe_path: Option<String>,
    pub nvenc_h264: bool,
    pub nvenc_hevc: bool,
    pub qsv_h264: bool,
    pub server_port: u16,
    pub mcp_endpoint: String,
    #[serde(default)]
    pub mcp_tool_count: usize,
    pub media_base_url: String,
}

pub fn built_in_looks() -> Vec<(&'static str, &'static str, ColorGrade)> {
    vec![
        (
            "Cinematic",
            "Teal shadows with warm highlights and crisp contrast",
            ColorGrade {
                look: Some("Cinematic".into()),
                contrast: 16.0,
                saturation: -8.0,
                temperature: 8.0,
                tint: -4.0,
                ..Default::default()
            },
        ),
        (
            "Warm Film",
            "Golden sunlight tones with gentle analog contrast",
            ColorGrade {
                look: Some("Warm Film".into()),
                exposure: 0.08,
                contrast: 10.0,
                saturation: 12.0,
                temperature: 18.0,
                tint: 4.0,
                ..Default::default()
            },
        ),
        (
            "Cool Teal",
            "Modern crisp tech/studio look",
            ColorGrade {
                look: Some("Cool Teal".into()),
                contrast: 12.0,
                saturation: -4.0,
                temperature: -18.0,
                tint: -6.0,
                ..Default::default()
            },
        ),
        (
            "Noir",
            "High-contrast monochrome",
            ColorGrade {
                look: Some("Noir".into()),
                contrast: 28.0,
                saturation: -100.0,
                ..Default::default()
            },
        ),
        (
            "Vivid",
            "Punchy color and clarity for social clips",
            ColorGrade {
                look: Some("Vivid".into()),
                exposure: 0.05,
                contrast: 14.0,
                saturation: 24.0,
                temperature: 4.0,
                ..Default::default()
            },
        ),
        (
            "Soft Matte",
            "Lifted low-contrast editorial look",
            ColorGrade {
                look: Some("Soft Matte".into()),
                exposure: 0.12,
                contrast: -12.0,
                saturation: -14.0,
                temperature: 6.0,
                ..Default::default()
            },
        ),
    ]
}

fn parse_srt_timestamp(raw: &str) -> Option<f64> {
    let clean = raw.trim().replace(',', ".");
    let parts: Vec<&str> = clean.split(':').collect();
    if parts.len() != 3 {
        return None;
    }
    let h: f64 = parts[0].parse().ok()?;
    let m: f64 = parts[1].parse().ok()?;
    let s: f64 = parts[2].parse().ok()?;
    Some(h * 3600.0 + m * 60.0 + s)
}

pub fn parse_srt(content: &str) -> Vec<CaptionItem> {
    let normalized = content.replace("\r\n", "\n").replace('\r', "\n");
    let mut items = Vec::new();
    for block in normalized.split("\n\n") {
        let lines: Vec<&str> = block
            .lines()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty())
            .collect();
        if lines.len() < 2 {
            continue;
        }
        let Some(arrow_idx) = lines.iter().position(|l| l.contains("-->")) else {
            continue;
        };
        let mut ts = lines[arrow_idx].split("-->");
        let Some(start) = ts.next().and_then(parse_srt_timestamp) else {
            continue;
        };
        let Some(end) = ts.next().and_then(parse_srt_timestamp) else {
            continue;
        };
        if end <= start + 0.02 {
            continue;
        }
        let text = lines[arrow_idx + 1..].join("\n");
        if !text.trim().is_empty() {
            items.push(CaptionItem {
                id: Uuid::new_v4().to_string(),
                start,
                end,
                text,
            });
        }
    }
    items.sort_by(|a, b| a.start.total_cmp(&b.start));
    items
}

pub struct EditorStore {
    pub project: Project,
    pub project_rev: u64,
    pub scene_requests: std::collections::VecDeque<(String, String, serde_json::Value)>,
    pub playhead: f64,
    pub is_playing: bool,
    pub undo_stack: Vec<Project>,
    pub redo_stack: Vec<Project>,
    pub export_jobs: HashMap<String, ExportJobStatus>,
    pub mcp_logs: Vec<McpLogEntry>,
    pub runtime: RuntimeInfo,
    pub voices: Vec<VoiceInfo>,
    pub fonts: Vec<FontInfo>,
}

impl EditorStore {
    pub fn new(runtime: RuntimeInfo, voices: Vec<VoiceInfo>, fonts: Vec<FontInfo>) -> Self {
        Self {
            project: Project::default(),
            project_rev: (Uuid::new_v4().as_u128() >> 80) as u64,
            scene_requests: std::collections::VecDeque::new(),
            playhead: 0.0,
            is_playing: false,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            export_jobs: HashMap::new(),
            mcp_logs: Vec::new(),
            runtime,
            voices,
            fonts,
        }
    }

    pub fn push_undo(&mut self) {
        self.project_rev += 1;
        self.undo_stack.push(self.project.clone());
        if self.undo_stack.len() > 80 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) -> bool {
        if let Some(prev) = self.undo_stack.pop() {
            self.project_rev += 1;
            self.redo_stack.push(self.project.clone());
            self.project = prev;
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.redo_stack.pop() {
            self.project_rev += 1;
            self.undo_stack.push(self.project.clone());
            self.project = next;
            true
        } else {
            false
        }
    }

    pub fn log_mcp(&mut self, tool: &str, summary: impl Into<String>, ok: bool) {
        self.mcp_logs.push(McpLogEntry {
            id: Uuid::new_v4().to_string(),
            timestamp: Utc::now(),
            tool: tool.to_string(),
            summary: summary.into(),
            ok,
        });
        if self.mcp_logs.len() > 100 {
            self.mcp_logs.remove(0);
        }
    }

    fn clear_overlap(&mut self, track_id: &str, start: f64, end: f64, ignore_ids: &HashSet<String>) {
        let mut updated = Vec::with_capacity(self.project.clips.len() + 2);
        for mut c in self.project.clips.drain(..) {
            if c.track_id != track_id || ignore_ids.contains(&c.id) {
                updated.push(c);
                continue;
            }
            let c_start = c.start;
            let c_end = c.end();
            if c_end <= start + 1e-4 || c_start >= end - 1e-4 {
                updated.push(c);
            } else if c_start < start - 1e-4 && c_end > end + 1e-4 {
                let mut right = c.clone();
                right.id = Uuid::new_v4().to_string();
                let right_shift = end - c_start;
                right.start = end;
                right.duration = c_end - end;
                if right.kind.uses_source() {
                    right.source_start += right_shift * right.speed;
                }
                right.link_id = None;
                right.clamp_fades();

                c.duration = start - c_start;
                c.clamp_fades();
                updated.push(c);
                updated.push(right);
            } else if c_start < start - 1e-4 {
                c.duration = start - c_start;
                c.clamp_fades();
                updated.push(c);
            } else if c_end > end + 1e-4 {
                let delta = end - c_start;
                c.start = end;
                c.duration = c_end - end;
                if c.kind.uses_source() {
                    c.source_start += delta * c.speed;
                }
                c.clamp_fades();
                updated.push(c);
            }
        }
        self.project.clips = updated;
    }

    pub fn add_clip(
        &mut self,
        asset_id: &str,
        start: Option<f64>,
        track_ref: Option<&str>,
        source_start: Option<f64>,
        duration: Option<f64>,
    ) -> Result<Vec<Clip>, String> {
        let asset = self
            .project
            .asset(asset_id)
            .cloned()
            .ok_or_else(|| format!("Media asset not found: {asset_id}"))?;

        let clip_kind = match asset.kind {
            MediaKind::Video => ClipKind::Video,
            MediaKind::Audio => ClipKind::Audio,
            MediaKind::Image => ClipKind::Image,
        };
        let target_track = if let Some(tr) = track_ref {
            self.project
                .track_by_ref(tr)
                .filter(|t| t.kind == clip_kind.track_kind())
                .cloned()
                .ok_or_else(|| format!("Track not found or wrong kind: {tr}"))?
        } else {
            self.project
                .default_track(clip_kind.track_kind())
                .cloned()
                .ok_or_else(|| "No track available".to_string())?
        };
        if target_track.locked {
            return Err(format!("Track {} is locked", target_track.name));
        }

        let src_start = source_start.unwrap_or(0.0).max(0.0);
        let default_dur = match asset.kind {
            MediaKind::Image => 5.0,
            _ => (asset.duration - src_start).max(0.1),
        };
        let dur = duration.unwrap_or(default_dur).max(0.05);
        let pos = start
            .unwrap_or_else(|| self.project.track_end(&target_track.id))
            .max(0.0);

        self.push_undo();

        let link_id = if asset.kind == MediaKind::Video && asset.has_audio {
            Some(Uuid::new_v4().to_string())
        } else {
            None
        };

        let main_clip = Clip {
            id: Uuid::new_v4().to_string(),
            track_id: target_track.id.clone(),
            kind: clip_kind,
            asset_id: Some(asset.id.clone()),
            scene_id: None,
            name: asset.name.clone(),
            start: pos,
            duration: dur,
            source_start: src_start,
            speed: 1.0,
            gain_db: 0.0,
            fade_in: 0.0,
            fade_out: 0.0,
            link_id: link_id.clone(),
            grade: None,
            transform: None,
            motion: None,
            mask: None,
            transition_in: None,
            text: None,
            color: None,
        };

        let ignore = HashSet::new();
        self.clear_overlap(&main_clip.track_id, main_clip.start, main_clip.end(), &ignore);
        self.project.clips.push(main_clip.clone());
        let mut created = vec![main_clip];

        if let Some(lid) = link_id {
            if let Some(audio_track) = self.project.default_track(TrackKind::Audio).cloned() {
                if !audio_track.locked {
                    let audio_clip = Clip {
                        id: Uuid::new_v4().to_string(),
                        track_id: audio_track.id.clone(),
                        kind: ClipKind::Audio,
                        asset_id: Some(asset.id.clone()),
                        scene_id: None,
                        name: format!("{} (Audio)", asset.name),
                        start: pos,
                        duration: dur,
                        source_start: src_start,
                        speed: 1.0,
                        gain_db: 0.0,
                        fade_in: 0.0,
                        fade_out: 0.0,
                        link_id: Some(lid),
                        grade: None,
                        transform: None,
                        motion: None,
                        mask: None,
                        transition_in: None,
                        text: None,
                        color: None,
                    };
                    self.clear_overlap(
                        &audio_clip.track_id,
                        audio_clip.start,
                        audio_clip.end(),
                        &ignore,
                    );
                    self.project.clips.push(audio_clip.clone());
                    created.push(audio_clip);
                }
            }
        }

        self.sort_clips();
        Ok(created)
    }

    pub fn add_title(
        &mut self,
        text: String,
        start: f64,
        duration: f64,
        track_ref: Option<&str>,
    ) -> Result<Clip, String> {
        let dur = duration.max(0.1);
        let pos = start.max(0.0);
        let (target_track, auto_new_track) = if let Some(tr) = track_ref {
            let found = self
                .project
                .track_by_ref(tr)
                .filter(|t| t.kind == TrackKind::Video)
                .cloned()
                .ok_or_else(|| format!("Video track not found: {tr}"))?;
            (found, false)
        } else {
            let v_tracks: Vec<Track> = self
                .project
                .tracks
                .iter()
                .filter(|t| t.kind == TrackKind::Video)
                .cloned()
                .collect();
            let free_above_v1 = v_tracks.iter().skip(1).find(|t| {
                !t.locked
                    && !self
                        .project
                        .clips
                        .iter()
                        .any(|c| c.track_id == t.id && c.end() > pos + 1e-4 && c.start < pos + dur - 1e-4)
            });
            if let Some(found) = free_above_v1 {
                (found.clone(), false)
            } else {
                let next_idx = v_tracks.len() + 1;
                (Track::new(TrackKind::Video, format!("V{next_idx}")), true)
            }
        };
        if target_track.locked {
            return Err(format!("Track {} is locked", target_track.name));
        }

        self.push_undo();
        if auto_new_track {
            self.project.tracks.push(target_track.clone());
        }
        let clip = Clip {
            id: Uuid::new_v4().to_string(),
            track_id: target_track.id.clone(),
            kind: ClipKind::Text,
            asset_id: None,
            scene_id: None,
            name: text.chars().take(24).collect(),
            start: pos,
            duration: dur,
            source_start: 0.0,
            speed: 1.0,
            gain_db: 0.0,
            fade_in: 0.2,
            fade_out: 0.2,
            link_id: None,
            grade: None,
            transform: None,
            motion: None,
            mask: None,
            transition_in: None,
            text: Some(TextStyle {
                text,
                ..Default::default()
            }),
            color: None,
        };
        let ignore = HashSet::new();
        self.clear_overlap(&clip.track_id, clip.start, clip.end(), &ignore);
        self.project.clips.push(clip.clone());
        self.sort_clips();
        Ok(clip)
    }

    pub fn move_clip(
        &mut self,
        clip_id: &str,
        new_start: f64,
        new_track_ref: Option<&str>,
    ) -> Result<Vec<Clip>, String> {
        let base = self
            .project
            .clips
            .iter()
            .find(|c| c.id == clip_id)
            .cloned()
            .ok_or_else(|| format!("Clip not found: {clip_id}"))?;

        let new_start = new_start.max(0.0);
        let delta = new_start - base.start;

        let new_track_id = if let Some(tr) = new_track_ref {
            let t = self
                .project
                .track_by_ref(tr)
                .filter(|t| t.kind == base.kind.track_kind())
                .ok_or_else(|| format!("Invalid target track: {tr}"))?;
            if t.locked {
                return Err(format!("Track {} is locked", t.name));
            }
            Some(t.id.clone())
        } else {
            None
        };

        let mut moved_ids = HashSet::new();
        moved_ids.insert(base.id.clone());
        if let Some(lid) = &base.link_id {
            for c in &self.project.clips {
                if c.link_id.as_deref() == Some(lid.as_str()) {
                    moved_ids.insert(c.id.clone());
                }
            }
        }

        for c in &self.project.clips {
            if moved_ids.contains(&c.id) {
                if let Some(t) = self.project.tracks.iter().find(|t| t.id == c.track_id) {
                    if t.locked {
                        return Err(format!("Track {} is locked", t.name));
                    }
                }
            }
        }

        self.push_undo();
        let mut ranges_to_clear = Vec::new();
        for c in &mut self.project.clips {
            if moved_ids.contains(&c.id) {
                c.start = (c.start + delta).max(0.0);
                if c.id == clip_id {
                    if let Some(ref tid) = new_track_id {
                        c.track_id = tid.clone();
                    }
                }
                ranges_to_clear.push((c.track_id.clone(), c.start, c.end()));
            }
        }
        for (tid, s, e) in ranges_to_clear {
            self.clear_overlap(&tid, s, e, &moved_ids);
        }
        self.sort_clips();

        Ok(self
            .project
            .clips
            .iter()
            .filter(|c| moved_ids.contains(&c.id))
            .cloned()
            .collect())
    }

    pub fn trim_clip(
        &mut self,
        clip_id: &str,
        new_start: Option<f64>,
        new_end: Option<f64>,
    ) -> Result<Vec<Clip>, String> {
        let base = self
            .project
            .clips
            .iter()
            .find(|c| c.id == clip_id)
            .cloned()
            .ok_or_else(|| format!("Clip not found: {clip_id}"))?;

        let mut group_ids = HashSet::new();
        group_ids.insert(base.id.clone());
        if let Some(lid) = &base.link_id {
            for c in &self.project.clips {
                if c.link_id.as_deref() == Some(lid.as_str()) {
                    group_ids.insert(c.id.clone());
                }
            }
        }

        let target_start = new_start.unwrap_or(base.start).max(0.0);
        let target_end = new_end.unwrap_or(base.end());
        if target_end - target_start < 0.05 {
            return Err("Clip duration must be at least 0.05s".to_string());
        }

        let start_delta = target_start - base.start;
        let end_delta = target_end - base.end();

        self.push_undo();
        let mut ranges_to_clear = Vec::new();
        for c in &mut self.project.clips {
            if !group_ids.contains(&c.id) {
                continue;
            }
            if new_start.is_some() {
                let mut d = start_delta;
                if c.kind.uses_source() && c.source_start + d * c.speed < 0.0 {
                    d = -c.source_start / c.speed;
                }
                c.start = (c.start + d).max(0.0);
                c.duration = (c.duration - d).max(0.05);
                if c.kind.uses_source() {
                    c.source_start = (c.source_start + d * c.speed).max(0.0);
                }
            }
            if new_end.is_some() {
                let mut new_dur = (c.duration + end_delta).max(0.05);
                if c.kind.uses_source() {
                    if let Some(aid) = &c.asset_id {
                        if let Some(a) = self.project.assets.iter().find(|a| &a.id == aid) {
                            let max_dur = ((a.duration - c.source_start) / c.speed).max(0.05);
                            new_dur = new_dur.min(max_dur);
                        }
                    }
                }
                c.duration = new_dur;
            }
            c.clamp_fades();
            ranges_to_clear.push((c.track_id.clone(), c.start, c.end()));
        }

        for (tid, s, e) in ranges_to_clear {
            self.clear_overlap(&tid, s, e, &group_ids);
        }
        self.sort_clips();

        Ok(self
            .project
            .clips
            .iter()
            .filter(|c| group_ids.contains(&c.id))
            .cloned()
            .collect())
    }

    pub fn split_clip(&mut self, clip_id: &str, at: f64) -> Result<Vec<Clip>, String> {
        let base = self
            .project
            .clips
            .iter()
            .find(|c| c.id == clip_id)
            .cloned()
            .ok_or_else(|| format!("Clip not found: {clip_id}"))?;

        if at <= base.start + 0.03 || at >= base.end() - 0.03 {
            return Err("Split point must be strictly inside the clip".to_string());
        }

        let mut targets = vec![base.id.clone()];
        if let Some(lid) = &base.link_id {
            for c in &self.project.clips {
                if c.id != base.id
                    && c.link_id.as_deref() == Some(lid.as_str())
                    && at > c.start + 0.03
                    && at < c.end() - 0.03
                {
                    targets.push(c.id.clone());
                }
            }
        }

        self.push_undo();
        let right_link = if targets.len() > 1 {
            Some(Uuid::new_v4().to_string())
        } else {
            None
        };

        let mut new_right_clips = Vec::new();
        for c in &mut self.project.clips {
            if !targets.contains(&c.id) {
                continue;
            }
            let left_dur = at - c.start;
            let right_dur = c.end() - at;
            let mut right = c.clone();
            right.id = Uuid::new_v4().to_string();
            right.start = at;
            right.duration = right_dur;
            if right.kind.uses_source() {
                right.source_start += left_dur * right.speed;
            }
            right.link_id = right_link.clone();
            right.fade_in = 0.0;
            right.transition_in = None;
            if let Some(ref mut tf) = right.transform {
                tf.zoom_moves.clear();
            }
            right.clamp_fades();

            c.duration = left_dur;
            c.fade_out = 0.0;
            c.clamp_fades();
            new_right_clips.push(right);
        }

        self.project.clips.extend(new_right_clips.clone());
        self.sort_clips();
        Ok(new_right_clips)
    }

    pub fn delete_clips(&mut self, clip_ids: &[String], ripple: bool) -> Result<usize, String> {
        let mut to_delete: HashSet<String> = clip_ids.iter().cloned().collect();
        let link_ids: HashSet<String> = self
            .project
            .clips
            .iter()
            .filter(|c| to_delete.contains(&c.id))
            .filter_map(|c| c.link_id.clone())
            .collect();
        for c in &self.project.clips {
            if let Some(lid) = &c.link_id {
                if link_ids.contains(lid) {
                    to_delete.insert(c.id.clone());
                }
            }
        }

        let deleted_clips: Vec<Clip> = self
            .project
            .clips
            .iter()
            .filter(|c| to_delete.contains(&c.id))
            .cloned()
            .collect();
        if deleted_clips.is_empty() {
            return Ok(0);
        }

        self.push_undo();
        self.project.clips.retain(|c| !to_delete.contains(&c.id));

        if ripple {
            let mut by_track: HashMap<String, Vec<(f64, f64)>> = HashMap::new();
            for c in &deleted_clips {
                by_track
                    .entry(c.track_id.clone())
                    .or_default()
                    .push((c.start, c.end()));
            }
            for (tid, mut spans) in by_track {
                spans.sort_by(|a, b| a.0.total_cmp(&b.0));
                for (s, e) in spans.into_iter().rev() {
                    let gap = e - s;
                    for c in &mut self.project.clips {
                        if c.track_id == tid && c.start >= e - 1e-4 {
                            c.start = (c.start - gap).max(0.0);
                        }
                    }
                }
            }
        }
        self.sort_clips();
        Ok(deleted_clips.len())
    }

    pub fn remove_range(
        &mut self,
        start: f64,
        end: f64,
        track_refs: Option<&[String]>,
    ) -> Result<(), String> {
        if end <= start + 1e-4 {
            return Err("Range end must be greater than start".to_string());
        }
        let target_track_ids: HashSet<String> = if let Some(refs) = track_refs {
            refs.iter()
                .filter_map(|r| self.project.track_by_ref(r))
                .filter(|t| !t.locked)
                .map(|t| t.id.clone())
                .collect()
        } else {
            self.project
                .tracks
                .iter()
                .filter(|t| !t.locked)
                .map(|t| t.id.clone())
                .collect()
        };

        let gap = end - start;
        self.push_undo();

        let mut next_clips = Vec::with_capacity(self.project.clips.len() + 2);
        for mut c in self.project.clips.drain(..) {
            if !target_track_ids.contains(&c.track_id) {
                next_clips.push(c);
                continue;
            }
            let cs = c.start;
            let ce = c.end();
            if ce <= start + 1e-4 {
                next_clips.push(c);
            } else if cs >= end - 1e-4 {
                c.start = (c.start - gap).max(0.0);
                next_clips.push(c);
            } else if cs < start - 1e-4 && ce > end + 1e-4 {
                let mut right = c.clone();
                right.id = Uuid::new_v4().to_string();
                let cut_len = end - cs;
                right.start = start;
                right.duration = ce - end;
                if right.kind.uses_source() {
                    right.source_start += cut_len * right.speed;
                }
                right.link_id = None;
                right.clamp_fades();

                c.duration = start - cs;
                c.clamp_fades();
                next_clips.push(c);
                next_clips.push(right);
            } else if cs < start - 1e-4 {
                c.duration = start - cs;
                c.clamp_fades();
                next_clips.push(c);
            } else if ce > end + 1e-4 {
                let delta = end - cs;
                c.start = start;
                c.duration = ce - end;
                if c.kind.uses_source() {
                    c.source_start += delta * c.speed;
                }
                c.clamp_fades();
                next_clips.push(c);
            }
        }
        self.project.clips = next_clips;
        self.sort_clips();
        Ok(())
    }

    pub fn set_speed(&mut self, clip_id: &str, speed: f64) -> Result<Vec<Clip>, String> {
        let speed = speed.clamp(0.1, 16.0);
        let base = self
            .project
            .clips
            .iter()
            .find(|c| c.id == clip_id)
            .cloned()
            .ok_or_else(|| format!("Clip not found: {clip_id}"))?;

        let mut group = HashSet::new();
        group.insert(base.id.clone());
        if let Some(lid) = &base.link_id {
            for c in &self.project.clips {
                if c.link_id.as_deref() == Some(lid.as_str()) {
                    group.insert(c.id.clone());
                }
            }
        }

        self.push_undo();
        let mut shift_tracks: Vec<(String, f64, f64)> = Vec::new();
        for c in &mut self.project.clips {
            if group.contains(&c.id) {
                let source_span = c.duration * c.speed;
                let old_end = c.end();
                c.speed = speed;
                c.duration = (source_span / speed).max(0.05);
                c.clamp_fades();
                let delta = c.end() - old_end;
                shift_tracks.push((c.track_id.clone(), old_end, delta));
            }
        }

        for (tid, old_end, delta) in shift_tracks {
            if delta.abs() > 1e-4 {
                for c in &mut self.project.clips {
                    if !group.contains(&c.id) && c.track_id == tid && c.start >= old_end - 1e-4 {
                        c.start = (c.start + delta).max(0.0);
                    }
                }
            }
        }
        self.sort_clips();

        Ok(self
            .project
            .clips
            .iter()
            .filter(|c| group.contains(&c.id))
            .cloned()
            .collect())
    }

    pub fn set_grade(&mut self, clip_ids: &[String], grade: ColorGrade) -> Result<usize, String> {
        let id_set: HashSet<&str> = clip_ids.iter().map(|s| s.as_str()).collect();
        let mut count = 0;
        self.push_undo();
        for c in &mut self.project.clips {
            if id_set.contains(c.id.as_str())
                && matches!(c.kind, ClipKind::Video | ClipKind::Image)
            {
                c.grade = Some(grade.clone());
                count += 1;
            }
        }
        if count == 0 {
            self.undo_stack.pop();
            return Err("No matching visual clips found".to_string());
        }
        Ok(count)
    }

    pub fn set_transform(
        &mut self,
        clip_id: &str,
        transform: Option<ClipTransform>,
    ) -> Result<Clip, String> {
        self.push_undo();
        if let Some(c) = self.project.clips.iter_mut().find(|c| c.id == clip_id) {
            if !matches!(c.kind, ClipKind::Video | ClipKind::Image | ClipKind::Solid) {
                self.undo_stack.pop();
                return Err("Transform applies only to video, image, or solid clips".into());
            }
            c.transform = transform.and_then(|mut tf| {
                tf.scale = tf.scale.clamp(0.1, 4.0);
                tf.x = tf.x.clamp(-1.0, 1.0);
                tf.y = tf.y.clamp(-1.0, 1.0);
                tf.rotation = tf.rotation.clamp(-180.0, 180.0);
                if let Some(f) = &mut tf.reframe {
                    f.x = f.x.clamp(0., 1.);
                    f.y = f.y.clamp(0., 1.);
                }
                if tf.is_identity() {
                    None
                } else {
                    Some(tf)
                }
            });
            return Ok(c.clone());
        }
        self.undo_stack.pop();
        Err(format!("Clip not found: {clip_id}"))
    }

    pub fn add_zoom(&mut self, clip_id: &str, mut zoom: ZoomMove) -> Result<Clip, String> {
        self.push_undo();
        if let Some(c) = self.project.clips.iter_mut().find(|c| c.id == clip_id) {
            if !matches!(c.kind, ClipKind::Video | ClipKind::Image) {
                self.undo_stack.pop();
                return Err("Zoom moves apply only to video or image clips".into());
            }
            zoom.start = zoom.start.clamp(0.0, (c.duration - 0.1).max(0.0));
            zoom.duration = zoom
                .duration
                .clamp(0.2, (c.duration - zoom.start).max(0.2));
            zoom.ease = zoom.ease.clamp(0.05, zoom.duration * 0.48);
            zoom.scale = zoom.scale.clamp(1.05, 4.0);
            zoom.focus_x = zoom.focus_x.clamp(0.0, 1.0);
            zoom.focus_y = zoom.focus_y.clamp(0.0, 1.0);

            let mut tf = c.transform.clone().unwrap_or_default();
            tf.zoom_moves.push(zoom);
            tf.zoom_moves.sort_by(|a, b| a.start.total_cmp(&b.start));
            c.transform = Some(tf);
            return Ok(c.clone());
        }
        self.undo_stack.pop();
        Err(format!("Clip not found: {clip_id}"))
    }

    pub fn remove_zoom(&mut self, clip_id: &str, zoom_id: Option<&str>) -> Result<Clip, String> {
        self.push_undo();
        if let Some(c) = self.project.clips.iter_mut().find(|c| c.id == clip_id) {
            if let Some(ref mut tf) = c.transform {
                if let Some(zid) = zoom_id {
                    tf.zoom_moves.retain(|z| z.id != zid);
                } else {
                    tf.zoom_moves.clear();
                }
                if tf.is_identity() {
                    c.transform = None;
                }
            }
            return Ok(c.clone());
        }
        self.undo_stack.pop();
        Err(format!("Clip not found: {clip_id}"))
    }

    pub fn set_mask(&mut self, clip_id: &str, mask: Option<ClipMask>) -> Result<Clip, String> {
        self.push_undo();
        if let Some(c) = self.project.clips.iter_mut().find(|c| c.id == clip_id) {
            if !matches!(c.kind, ClipKind::Video | ClipKind::Image | ClipKind::Solid) {
                self.undo_stack.pop();
                return Err("Mask applies only to visual clips".into());
            }
            c.mask = mask.map(|mut m| {
                m.corner_radius = m.corner_radius.clamp(0.0, 200.0);
                m.border_width = m.border_width.clamp(0.0, 24.0);
                m
            });
            return Ok(c.clone());
        }
        self.undo_stack.pop();
        Err(format!("Clip not found: {clip_id}"))
    }

    pub fn set_captions(
        &mut self,
        items: Option<Vec<CaptionItem>>,
        style: Option<CaptionStyle>,
        append: bool,
        hidden: Option<bool>,
    ) {
        self.push_undo();
        if let Some(new_items) = items {
            if append {
                self.project.captions.extend(new_items);
            } else {
                self.project.captions = new_items;
            }
            self.project
                .captions
                .sort_by(|a, b| a.start.total_cmp(&b.start));
        }
        if let Some(st) = style {
            self.project.caption_style = st;
        }
        if let Some(h) = hidden {
            self.project.captions_hidden = h;
        }
    }

    pub fn upsert_caption(
        &mut self,
        id: Option<String>,
        start: f64,
        end: f64,
        text: String,
    ) -> CaptionItem {
        self.push_undo();
        let s = start.max(0.0);
        let e = end.max(s + 0.15);
        if let Some(cid) = id {
            if let Some(existing) = self.project.captions.iter_mut().find(|c| c.id == cid) {
                existing.start = s;
                existing.end = e;
                existing.text = text;
                let out = existing.clone();
                self.project
                    .captions
                    .sort_by(|a, b| a.start.total_cmp(&b.start));
                return out;
            }
        }
        let item = CaptionItem {
            id: Uuid::new_v4().to_string(),
            start: s,
            end: e,
            text,
        };
        self.project.captions.push(item.clone());
        self.project
            .captions
            .sort_by(|a, b| a.start.total_cmp(&b.start));
        item
    }

    pub fn delete_caption(&mut self, id: &str) -> bool {
        let before = self.project.captions.len();
        if before == 0 {
            return false;
        }
        self.push_undo();
        self.project.captions.retain(|c| c.id != id);
        if self.project.captions.len() == before {
            self.undo_stack.pop();
            false
        } else {
            true
        }
    }

    pub fn set_audio(
        &mut self,
        clip_id: &str,
        gain_db: Option<f64>,
        fade_in: Option<f64>,
        fade_out: Option<f64>,
    ) -> Result<Clip, String> {
        self.push_undo();
        if let Some(c) = self.project.clips.iter_mut().find(|c| c.id == clip_id) {
            if let Some(g) = gain_db {
                c.gain_db = g.clamp(-60.0, 12.0);
            }
            if let Some(fi) = fade_in {
                c.fade_in = fi.max(0.0);
            }
            if let Some(fo) = fade_out {
                c.fade_out = fo.max(0.0);
            }
            c.clamp_fades();
            return Ok(c.clone());
        }
        self.undo_stack.pop();
        Err(format!("Clip not found: {clip_id}"))
    }

    pub fn set_transition(
        &mut self,
        clip_id: &str,
        transition: Option<Transition>,
    ) -> Result<Clip, String> {
        self.push_undo();
        if let Some(c) = self.project.clips.iter_mut().find(|c| c.id == clip_id) {
            c.transition_in = transition.map(|mut t| {
                t.duration = t.duration.clamp(0.1, (c.duration * 0.5).max(0.1));
                t
            });
            return Ok(c.clone());
        }
        self.undo_stack.pop();
        Err(format!("Clip not found: {clip_id}"))
    }

    pub fn set_motion(
        &mut self,
        clip_id: &str,
        motion: Option<ClipMotion>,
    ) -> Result<Clip, String> {
        self.push_undo();
        if let Some(c) = self.project.clips.iter_mut().find(|c| c.id == clip_id) {
            if !matches!(c.kind, ClipKind::Video | ClipKind::Image | ClipKind::Solid) {
                self.undo_stack.pop();
                return Err("Camera motion applies only to video, image, or solid clips".into());
            }
            c.motion = motion.and_then(|mut m| {
                if m.preset == MotionPreset::None {
                    None
                } else {
                    m.intensity = m.intensity.clamp(0.2, 2.0);
                    m.speed = m.speed.clamp(0.5, 2.0);
                    Some(m)
                }
            });
            return Ok(c.clone());
        }
        self.undo_stack.pop();
        Err(format!("Clip not found: {clip_id}"))
    }

    /// Finds an unlocked audio track with no overlapping clips in `[start, start + duration]`,
    /// preferring secondary audio tracks (`A2`, `A3`, ...) for SFX so `A1` narration is preserved.
    /// Creates a new audio track (`A3`, `A4`, ...) if all existing ones overlap.
    pub fn place_sfx_clip(
        &mut self,
        asset_id: &str,
        name: String,
        start: f64,
        track_ref: Option<&str>,
        gain_db: f64,
    ) -> Result<Clip, String> {
        let asset = self
            .project
            .asset(asset_id)
            .cloned()
            .ok_or_else(|| format!("Asset not found: {asset_id}"))?;
        let duration = asset.duration.max(0.1);
        let at = start.max(0.0);
        let end = at + duration;

        self.push_undo();

        let target_tid = if let Some(tr) = track_ref {
            let t = self
                .project
                .track_by_ref(tr)
                .filter(|t| t.kind == TrackKind::Audio)
                .ok_or_else(|| format!("Audio track not found: {tr}"))?;
            if t.locked {
                self.undo_stack.pop();
                return Err(format!("Audio track {} is locked", t.name));
            }
            t.id.clone()
        } else {
            let audio_tracks: Vec<(String, String)> = self
                .project
                .tracks
                .iter()
                .filter(|t| t.kind == TrackKind::Audio && !t.locked)
                .map(|t| (t.id.clone(), t.name.clone()))
                .collect();

            // Prefer A2, A3, ... over A1 so SFX doesn't collide with dialogue/narration
            let mut candidates: Vec<String> = audio_tracks
                .iter()
                .skip(1)
                .map(|(id, _)| id.clone())
                .collect();
            if let Some((first_id, _)) = audio_tracks.first() {
                candidates.push(first_id.clone());
            }

            let free = candidates.into_iter().find(|tid| {
                !self.project.clips.iter().any(|c| {
                    c.track_id == *tid && c.end() > at + 1e-4 && c.start < end - 1e-4
                })
            });

            if let Some(tid) = free {
                tid
            } else {
                let count = self
                    .project
                    .tracks
                    .iter()
                    .filter(|t| t.kind == TrackKind::Audio)
                    .count()
                    + 1;
                let nt = Track::new(TrackKind::Audio, format!("A{count}"));
                let id = nt.id.clone();
                self.project.tracks.push(nt);
                id
            }
        };

        let ignore = HashSet::new();
        self.clear_overlap(&target_tid, at, end, &ignore);

        let clip = Clip {
            id: Uuid::new_v4().to_string(),
            track_id: target_tid,
            kind: ClipKind::Audio,
            asset_id: Some(asset.id),
            scene_id: None,
            name,
            start: at,
            duration,
            source_start: 0.0,
            speed: 1.0,
            gain_db: gain_db.clamp(-60.0, 12.0),
            fade_in: 0.0,
            fade_out: 0.0,
            link_id: None,
            grade: None,
            transform: None,
            motion: None,
            mask: None,
            transition_in: None,
            text: None,
            color: None,
        };
        self.project.clips.push(clip.clone());
        self.sort_clips();
        Ok(clip)
    }

    pub fn set_title_style(&mut self, clip_id: &str, style: TextStyle) -> Result<Clip, String> {
        self.push_undo();
        if let Some(c) = self.project.clips.iter_mut().find(|c| c.id == clip_id) {
            if c.kind != ClipKind::Text {
                self.undo_stack.pop();
                return Err("Clip is not a text title".to_string());
            }
            c.name = style.text.chars().take(24).collect();
            c.text = Some(style);
            return Ok(c.clone());
        }
        self.undo_stack.pop();
        Err(format!("Clip not found: {clip_id}"))
    }

    pub fn add_track(&mut self, kind: TrackKind) -> Track {
        self.push_undo();
        let count = self.project.tracks.iter().filter(|t| t.kind == kind).count() + 1;
        let prefix = match kind {
            TrackKind::Video => "V",
            TrackKind::Audio => "A",
        };
        let track = Track::new(kind, format!("{prefix}{count}"));
        self.project.tracks.push(track.clone());
        track
    }

    pub fn set_track(
        &mut self,
        track_ref: &str,
        hidden: Option<bool>,
        muted: Option<bool>,
        solo: Option<bool>,
        locked: Option<bool>,
        gain_db: Option<f64>,
        name: Option<String>,
        duck_under: Option<Option<String>>,
        duck_db: Option<f64>,
    ) -> Result<Track, String> {
        // Resolve duck_under track label ("A1") -> track ID before mutable borrow
        let resolved_duck: Option<Option<String>> = match duck_under {
            Some(Some(ref r)) if !r.trim().is_empty() && !r.eq_ignore_ascii_case("none") => {
                let target = self
                    .project
                    .track_by_ref(r)
                    .filter(|t| t.kind == TrackKind::Audio)
                    .ok_or_else(|| format!("Duck trigger audio track not found: {r}"))?;
                Some(Some(target.id.clone()))
            }
            Some(_) => Some(None),
            None => None,
        };

        self.push_undo();
        if let Some(t) = self
            .project
            .tracks
            .iter_mut()
            .find(|t| t.id == track_ref || t.name.eq_ignore_ascii_case(track_ref))
        {
            if let Some(v) = hidden {
                t.hidden = v;
            }
            if let Some(v) = muted {
                t.muted = v;
            }
            if let Some(v) = solo {
                t.solo = v;
            }
            if let Some(v) = locked {
                t.locked = v;
            }
            if let Some(v) = gain_db {
                t.gain_db = v.clamp(-60.0, 12.0);
            }
            if let Some(v) = name {
                let trimmed = v.trim();
                if !trimmed.is_empty() {
                    t.name = trimmed.to_string();
                }
            }
            if let Some(du) = resolved_duck {
                if du.as_deref() == Some(t.id.as_str()) {
                    self.undo_stack.pop();
                    return Err("A track cannot duck under itself".into());
                }
                t.duck_under = du;
            }
            if let Some(ddb) = duck_db {
                t.duck_db = ddb.clamp(-30.0, -1.0);
            }
            return Ok(t.clone());
        }
        self.undo_stack.pop();
        Err(format!("Track not found: {track_ref}"))
    }

    pub fn set_sequence(
        &mut self,
        width: Option<u32>,
        height: Option<u32>,
        fps: Option<f64>,
        name: Option<String>,
    ) {
        self.push_undo();
        if let Some(w) = width {
            self.project.width = w.clamp(320, 7680);
        }
        if let Some(h) = height {
            self.project.height = h.clamp(240, 4320);
        }
        if let Some(f) = fps {
            self.project.fps = f.clamp(12.0, 120.0);
        }
        if let Some(n) = name {
            if !n.trim().is_empty() {
                self.project.name = n.trim().to_string();
            }
        }
    }

    pub fn set_marker(&mut self, time: f64, label: String, color: Option<String>) -> Marker {
        self.push_undo();
        let m = Marker {
            id: Uuid::new_v4().to_string(),
            time: time.max(0.0),
            label,
            color: color.unwrap_or_else(|| "#f59e0b".to_string()),
        };
        self.project.markers.push(m.clone());
        self.project
            .markers
            .sort_by(|a, b| a.time.total_cmp(&b.time));
        m
    }

    pub fn set_in_out(&mut self, in_point: Option<f64>, out_point: Option<f64>) {
        self.push_undo();
        self.project.in_point = in_point.map(|v| v.max(0.0));
        self.project.out_point = out_point.map(|v| v.max(0.0));
    }

    pub fn remove_asset(&mut self, asset_id: &str) -> Result<usize, String> {
        if !self.project.assets.iter().any(|a| a.id == asset_id) {
            return Err(format!("Media asset not found: {asset_id}"));
        }
        if self.project.beat_edits.iter().any(|r| r.source_id == asset_id) {
            return Err("Remove the retimed audio before removing its original source".into());
        }
        if let Some(rows) = self.project.motion_scenes.as_ref().and_then(|t| t["scenes"].as_array()) {
            let active: HashSet<_> = self.project.clips.iter().filter_map(|c| c.scene_id.as_deref()).collect();
            if rows.iter().any(|row| {
                row["backgroundAssetId"].as_str() == Some(asset_id)
                    && row["id"].as_str().is_some_and(|id| active.contains(id))
            }) {
                return Err("Asset is the background of a motion scene on the timeline".into());
            }
            // A hidden layer may be switched back on after reopening.
            if rows.iter().any(|row| {
                row["id"].as_str().is_some_and(|id| active.contains(id))
                    && row["overlays"].as_array().is_some_and(|layers| {
                        layers.iter().any(|l| l["assetId"].as_str() == Some(asset_id))
                    })
            }) {
                return Err("Remove the image layer from the motion scene first".into());
            }
        }
        self.push_undo();
        self.project.assets.retain(|a| a.id != asset_id);
        self.project.beat_edits.retain(|r| r.asset_id != asset_id);
        let before = self.project.clips.len();
        self.project
            .clips
            .retain(|c| c.asset_id.as_deref() != Some(asset_id));
        Ok(before.saturating_sub(self.project.clips.len()))
    }

    pub fn duplicate_clip(&mut self, clip_id: &str) -> Result<Vec<Clip>, String> {
        let target = self
            .project
            .clips
            .iter()
            .find(|c| c.id == clip_id)
            .cloned()
            .ok_or_else(|| format!("Clip not found: {clip_id}"))?;
        let new_start = target.end();
        let new_link = target.link_id.as_ref().map(|_| Uuid::new_v4().to_string());
        let linked = target.link_id.as_ref().and_then(|lid| {
            self.project
                .clips
                .iter()
                .find(|c| c.id != target.id && c.link_id.as_deref() == Some(lid.as_str()))
                .cloned()
        });

        self.push_undo();
        let mut dup_main = target.clone();
        dup_main.id = Uuid::new_v4().to_string();
        dup_main.start = new_start;
        dup_main.link_id = new_link.clone();
        let ignore = HashSet::new();
        self.clear_overlap(&dup_main.track_id, dup_main.start, dup_main.end(), &ignore);
        self.project.clips.push(dup_main.clone());
        let mut created = vec![dup_main];

        if let Some(mut dup_linked) = linked {
            dup_linked.id = Uuid::new_v4().to_string();
            dup_linked.start = new_start;
            dup_linked.link_id = new_link;
            self.clear_overlap(
                &dup_linked.track_id,
                dup_linked.start,
                dup_linked.end(),
                &ignore,
            );
            self.project.clips.push(dup_linked.clone());
            created.push(dup_linked);
        }
        self.sort_clips();
        Ok(created)
    }

    fn sort_clips(&mut self) {
        self.project
            .clips
            .sort_by(|a, b| a.start.total_cmp(&b.start).then_with(|| a.id.cmp(&b.id)));
    }
}

fn format_srt_timestamp(sec: f64) -> String {
    let total_ms = (sec.max(0.0) * 1000.0).round() as u64;
    let ms = total_ms % 1000;
    let total_s = total_ms / 1000;
    let s = total_s % 60;
    let m = (total_s / 60) % 60;
    let h = total_s / 3600;
    format!("{h:02}:{m:02}:{s:02},{ms:03}")
}

pub fn format_srt(captions: &[CaptionItem]) -> String {
    let mut sorted: Vec<&CaptionItem> = captions.iter().collect();
    sorted.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut out = String::new();
    for (idx, c) in sorted.into_iter().enumerate() {
        let t = c.text.trim();
        if t.is_empty() {
            continue;
        }
        out.push_str(&format!(
            "{}\n{} --> {}\n{}\n\n",
            idx + 1,
            format_srt_timestamp(c.start),
            format_srt_timestamp(c.end.max(c.start + 0.1)),
            t
        ));
    }
    out
}

pub(crate) fn local_data_root() -> Option<std::path::PathBuf> {
    std::env::var_os("CUTROOM_DATA_HOME").map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute()).or_else(dirs::data_local_dir)
}

pub fn session_autosave_path(session_id: &str) -> std::path::PathBuf {
    if session_id.is_empty() || session_id == "default" {
        return autosave_path();
    }
    let safe: String = session_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .take(64)
        .collect();
    let base = local_data_root()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("CutRoom")
        .join("sessions");
    let _ = std::fs::create_dir_all(&base);
    base.join(format!("{safe}.cutroom"))
}

pub fn write_session_autosave_atomic(session_id: &str, project: &Project) -> Result<(), String> {
    if project.clips.is_empty() && project.assets.is_empty() && project.captions.is_empty() {
        return Ok(());
    }
    let path = session_autosave_path(session_id);
    let tmp = path.with_extension("cutroom.tmp");
    let json = serde_json::to_string_pretty(project).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, json.as_bytes()).map_err(|e| e.to_string())?;
    let _ = std::fs::rename(&tmp, &path).or_else(|_| {
        std::fs::copy(&tmp, &path).map(|_| ())?;
        let _ = std::fs::remove_file(&tmp);
        Ok::<(), std::io::Error>(())
    });
    Ok(())
}

pub fn has_session_autosave(session_id: &str) -> bool {
    let p = session_autosave_path(session_id);
    p.exists() && std::fs::metadata(&p).map(|m| m.len() > 20).unwrap_or(false)
}

pub fn autosave_path() -> std::path::PathBuf {
    let base = local_data_root()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("CutRoom");
    let _ = std::fs::create_dir_all(&base);
    base.join("autosave.cutroom")
}

pub fn write_autosave_atomic(project: &Project) -> Result<(), String> {
    // Only persist non-empty edits so a fresh blank window doesn't overwrite recovery data
    if project.clips.is_empty() && project.assets.is_empty() && project.captions.is_empty() {
        return Ok(());
    }
    let path = autosave_path();
    let tmp = path.with_extension("cutroom.tmp");
    let json = serde_json::to_string_pretty(project).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, json.as_bytes()).map_err(|e| e.to_string())?;
    let _ = std::fs::rename(&tmp, &path).or_else(|_| {
        std::fs::copy(&tmp, &path).map(|_| ())?;
        let _ = std::fs::remove_file(&tmp);
        Ok::<(), std::io::Error>(())
    });
    Ok(())
}

pub fn has_autosave() -> bool {
    let p = autosave_path();
    p.exists() && std::fs::metadata(&p).map(|m| m.len() > 20).unwrap_or(false)
}
