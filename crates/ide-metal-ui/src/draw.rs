use serde::Serialize;

#[derive(Debug, Clone, Copy)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

#[derive(Debug, Clone)]
pub enum DrawCmd {
    Rect { x: f32, y: f32, w: f32, h: f32, color: Rgba, radius: f32 },
    Text { x: f32, y: f32, text: String, size: f32, color: Rgba },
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
        cmd: bool,
        shift: bool,
    },
    MouseDrag {
        x: f32,
        y: f32,
    },
    Scroll {
        x: f32,
        y: f32,
        dx: f32,
        dy: f32,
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
    Resize {
        width: f32,
        height: f32,
        scale: f32,
    },
}
