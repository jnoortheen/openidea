use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FontFamily {
    #[default]
    Mono,
    Ui,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct FontStyle {
    pub family: FontFamily,
    pub bold: bool,
    pub italic: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CursorKind {
    #[default]
    Arrow,
    IBeam,
    Pointer,
    ResizeEw,
    ResizeNs,
}

impl CursorKind {
    pub fn from_str_name(s: &str) -> Self {
        match s {
            "ibeam" | "text" => Self::IBeam,
            "pointer" | "hand" => Self::Pointer,
            "resize_ew" | "col-resize" | "ew-resize" => Self::ResizeEw,
            "resize_ns" | "row-resize" | "ns-resize" => Self::ResizeNs,
            _ => Self::Arrow,
        }
    }
}

#[derive(Debug, Clone)]
pub enum DrawCmd {
    Rect { x: f32, y: f32, w: f32, h: f32, color: Rgba, radius: f32 },
    RectStroke { x: f32, y: f32, w: f32, h: f32, thickness: f32, color: Rgba, radius: f32 },
    Line { x1: f32, y1: f32, x2: f32, y2: f32, thickness: f32, color: Rgba },
    Squiggle { x: f32, y: f32, w: f32, color: Rgba },
    Text { x: f32, y: f32, text: String, size: f32, color: Rgba, style: FontStyle },
    Icon { x: f32, y: f32, size: f32, name: String, tint: Option<Rgba>, dark: bool },
    Image { x: f32, y: f32, w: f32, h: f32, path: String, opacity: f32, radius: f32 },
    PushClip { x: f32, y: f32, w: f32, h: f32 },
    PopClip,
}

#[derive(Debug, Default, Clone)]
pub struct DrawList {
    pub clear_color: Option<Rgba>,
    pub commands: Vec<DrawCmd>,
}

impl DrawList {
    pub fn clear(&mut self) {
        self.clear_color = None;
        self.commands.clear();
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UiEvent {
    MouseDown {
        x: f32,
        y: f32,
        button: u32,
        click_count: u32,
        cmd: bool,
        ctrl: bool,
        alt: bool,
        shift: bool,
    },
    MouseUp {
        x: f32,
        y: f32,
        button: u32,
        cmd: bool,
        ctrl: bool,
        alt: bool,
        shift: bool,
    },
    MouseMove {
        x: f32,
        y: f32,
    },
    MouseDrag {
        x: f32,
        y: f32,
        button: u32,
    },
    Scroll {
        x: f32,
        y: f32,
        dx: f32,
        dy: f32,
        cmd: bool,
        shift: bool,
    },
    KeyDown {
        /// Characters ignoring modifiers (useful for shortcuts like Cmd+S).
        key: String,
        /// Typed characters including Shift/Option (useful for text insertion).
        text: String,
        key_code: u16,
        cmd: bool,
        ctrl: bool,
        alt: bool,
        shift: bool,
    },
    /// Committed text from native macOS IME / dead-key composition.
    TextInput {
        text: String,
    },
    /// Active IME preedit (composition) string and cursor offset in UTF-16 units.
    ImePreedit {
        text: String,
        cursor: usize,
    },
    Resize {
        width: f32,
        height: f32,
        scale: f32,
    },
    /// Native macOS menu bar item clicked.
    MenuAction {
        id: String,
    },
    /// Files dragged and dropped onto the window.
    FilesDropped {
        paths: Vec<String>,
        x: f32,
        y: f32,
    },
    /// Secondary window closed by the user.
    WindowClosed {
        id: String,
    },
}

#[derive(Debug, Clone)]
pub struct MenuItemSpec {
    pub id: String,
    pub title: String,
    pub key: String,
    pub cmd: bool,
    pub shift: bool,
    pub alt: bool,
    pub ctrl: bool,
    pub enabled: bool,
    pub separator: bool,
    pub submenu: Vec<MenuItemSpec>,
}

#[derive(Debug, Clone)]
pub struct WindowSpec {
    pub id: String,
    pub title: String,
    pub width: f32,
    pub height: f32,
    pub entry: Option<String>,
}
