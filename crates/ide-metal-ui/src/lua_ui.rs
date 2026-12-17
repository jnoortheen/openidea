use crate::draw::{DrawCmd, DrawList, Rgba, UiEvent};
use crate::rpc::ServerClient;
use mlua::{Function, Lua, LuaSerdeExt, Table, Value as LuaValue};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use parking_lot::Mutex;
use serde_json::Value as JsonValue;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

pub struct LuaUi {
    lua: Lua,
    script_path: PathBuf,
    draw_list: Arc<Mutex<DrawList>>,
    reload_pending: Arc<AtomicBool>,
    reload_count: u64,
    last_error: Option<String>,
    _watcher: Option<RecommendedWatcher>,
}

impl LuaUi {
    pub fn new(
        script_path: PathBuf,
        project_root: PathBuf,
        runtime: tokio::runtime::Handle,
        server: Option<Arc<ServerClient>>,
        on_wake: Arc<dyn Fn() + Send + Sync>,
    ) -> mlua::Result<Self> {
        let lua = Lua::new();
        let draw_list = Arc::new(Mutex::new(DrawList::default()));
        let reload_pending = Arc::new(AtomicBool::new(false));

        // Persistent state table preserved across hot reloads.
        let state = lua.create_table()?;
        lua.globals().set("STATE", state)?;

        let ide = lua.create_table()?;

        {
            let dl = draw_list.clone();
            ide.set(
                "clear",
                lua.create_function(move |_, (r, g, b, a): (f32, f32, f32, f32)| {
                    dl.lock().clear_color = Some(Rgba { r, g, b, a });
                    Ok(())
                })?,
            )?;
        }

        {
            let dl = draw_list.clone();
            ide.set(
                "rect",
                lua.create_function(
                    move |_,
                          (x, y, w, h, r, g, b, a, radius): (
                        f32,
                        f32,
                        f32,
                        f32,
                        f32,
                        f32,
                        f32,
                        f32,
                        Option<f32>,
                    )| {
                        dl.lock().commands.push(DrawCmd::Rect {
                            x,
                            y,
                            w,
                            h,
                            color: Rgba { r, g, b, a },
                            radius: radius.unwrap_or(0.0),
                        });
                        Ok(())
                    },
                )?,
            )?;
        }

        {
            let dl = draw_list.clone();
            ide.set(
                "text",
                lua.create_function(
                    move |_, (x, y, text, size, r, g, b, a): (f32, f32, String, f32, f32, f32, f32, f32)| {
                        dl.lock().commands.push(DrawCmd::Text { x, y, text, size, color: Rgba { r, g, b, a } });
                        Ok(())
                    },
                )?,
            )?;
        }

        {
            let dl = draw_list.clone();
            ide.set(
                "push_clip",
                lua.create_function(move |_, (x, y, w, h): (f32, f32, f32, f32)| {
                    dl.lock().commands.push(DrawCmd::PushClip { x, y, w, h });
                    Ok(())
                })?,
            )?;
        }

        {
            let dl = draw_list.clone();
            ide.set(
                "pop_clip",
                lua.create_function(move |_, ()| {
                    dl.lock().commands.push(DrawCmd::PopClip);
                    Ok(())
                })?,
            )?;
        }

        ide.set("utf16_len", lua.create_function(|_, s: String| Ok(s.encode_utf16().count()))?)?;

        ide.set(
            "char_width",
            lua.create_function(|_, size: f32| {
                // Menlo monospace horizontal advance ratio.
                Ok(size * 0.602_050_8)
            })?,
        )?;

        {
            let next_chan = Arc::new(AtomicU64::new(1));
            ide.set(
                "next_channel_id",
                lua.create_function(move |_, ()| Ok(next_chan.fetch_add(1, Ordering::Relaxed)))?,
            )?;
        }

        ide.set(
            "clipboard_get",
            lua.create_function(|_, ()| {
                #[cfg(target_os = "macos")]
                {
                    Ok(crate::macos::clipboard_get())
                }
                #[cfg(not(target_os = "macos"))]
                {
                    Ok(None::<String>)
                }
            })?,
        )?;

        ide.set(
            "clipboard_set",
            lua.create_function(|_, text: String| {
                #[cfg(target_os = "macos")]
                {
                    crate::macos::clipboard_set(&text);
                }
                #[cfg(not(target_os = "macos"))]
                {
                    let _ = text;
                }
                Ok(())
            })?,
        )?;

        {
            let root_str = project_root.display().to_string();
            ide.set("project_root", lua.create_function(move |_, ()| Ok(root_str.clone()))?)?;
        }

        {
            let srv = server.clone();
            ide.set(
                "server_info",
                lua.create_function(move |lua, ()| match &srv {
                    Some(s) => lua.to_value(s.info()),
                    None => Ok(LuaValue::Nil),
                })?,
            )?;
        }

        {
            let srv = server.clone();
            ide.set(
                "server_commands",
                lua.create_function(move |lua, ()| match &srv {
                    Some(s) => lua.to_value(s.commands()),
                    None => lua.to_value(&Vec::<String>::new()),
                })?,
            )?;
        }

        {
            let srv = server.clone();
            let rt = runtime.clone();
            ide.set(
                "invoke",
                lua.create_function(move |lua, (cmd, args): (String, Option<LuaValue>)| {
                    let Some(client) = &srv else {
                        return Ok((LuaValue::Nil, Some("openidea-server not connected".to_owned())));
                    };
                    let json_args: JsonValue = match args {
                        Some(v) => lua.from_value(v)?,
                        None => JsonValue::Object(Default::default()),
                    };
                    let res = rt.block_on(client.invoke(&cmd, json_args));
                    match res {
                        Ok(val) => Ok((lua.to_value(&val)?, None)),
                        Err(e) => Ok((LuaValue::Nil, Some(e.to_string()))),
                    }
                })?,
            )?;
        }

        {
            let srv = server.clone();
            ide.set(
                "poll_events",
                lua.create_function(move |lua, ()| match &srv {
                    Some(s) => lua.to_value(&s.drain_events()),
                    None => lua.to_value(&Vec::<JsonValue>::new()),
                })?,
            )?;
        }

        // Local filesystem helpers so the prototype UI works immediately even without a running server.
        ide.set(
            "list_dir",
            lua.create_function(|lua, dir: String| {
                let mut entries: Vec<(String, bool)> = Vec::new();
                if let Ok(rd) = std::fs::read_dir(&dir) {
                    for entry in rd.flatten() {
                        let name = entry.file_name().to_string_lossy().to_string();
                        if name == ".git" || name == "target" || name == "node_modules" {
                            continue;
                        }
                        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
                        entries.push((name, is_dir));
                    }
                }
                entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
                let tbl = lua.create_table()?;
                for (i, (name, is_dir)) in entries.into_iter().enumerate() {
                    let item = lua.create_table()?;
                    item.set("name", name)?;
                    item.set("is_dir", is_dir)?;
                    tbl.set(i + 1, item)?;
                }
                Ok(tbl)
            })?,
        )?;

        ide.set(
            "read_file",
            lua.create_function(|_, path: String| match std::fs::read_to_string(&path) {
                Ok(content) => Ok((Some(content), None::<String>)),
                Err(e) => Ok((None, Some(e.to_string()))),
            })?,
        )?;

        ide.set(
            "write_file",
            lua.create_function(|_, (path, content): (String, String)| match std::fs::write(&path, content) {
                Ok(()) => Ok((true, None::<String>)),
                Err(e) => Ok((false, Some(e.to_string()))),
            })?,
        )?;

        ide.set(
            "log",
            lua.create_function(|_, msg: String| {
                tracing::info!(target: "luau", "{msg}");
                Ok(())
            })?,
        )?;

        lua.globals().set("ide", ide)?;

        // Watch the Lua script's directory for instant live hot-reload.
        let watcher = start_watcher(&script_path, reload_pending.clone(), on_wake);

        let mut ui =
            Self { lua, script_path, draw_list, reload_pending, reload_count: 0, last_error: None, _watcher: watcher };
        ui.reload();
        Ok(ui)
    }

    pub fn check_hot_reload(&mut self) -> bool {
        if self.reload_pending.swap(false, Ordering::AcqRel) {
            self.reload();
            return true;
        }
        false
    }

    pub fn reload(&mut self) {
        let source = match std::fs::read_to_string(&self.script_path) {
            Ok(s) => s,
            Err(e) => {
                self.last_error = Some(format!("read {}: {e}", self.script_path.display()));
                tracing::error!("{}", self.last_error.as_deref().unwrap_or_default());
                return;
            }
        };

        self.reload_count += 1;
        let _ = self.lua.globals().set("RELOAD_COUNT", self.reload_count);

        match self.lua.load(&source).set_name(self.script_path.display().to_string()).exec() {
            Ok(()) => {
                self.last_error = None;
                tracing::info!(
                    reload = self.reload_count,
                    path = %self.script_path.display(),
                    "reloaded Luau UI"
                );
            }
            Err(e) => {
                self.last_error = Some(e.to_string());
                tracing::error!("Luau reload error: {e}");
            }
        }
    }

    pub fn on_event(&mut self, event: &UiEvent) {
        if self.last_error.is_some() {
            return;
        }
        let Ok(func) = self.lua.globals().get::<Function>("on_event") else {
            return;
        };
        let Ok(val) = self.lua.to_value(event) else {
            return;
        };
        if let Err(e) = func.call::<()>(val) {
            self.last_error = Some(format!("on_event error: {e}"));
            tracing::error!("Luau on_event error: {e}");
        }
    }

    pub fn render(&mut self, width: f32, height: f32) -> DrawList {
        self.check_hot_reload();
        {
            self.draw_list.lock().clear();
        }

        if let Some(err) = &self.last_error {
            return error_draw_list(width, height, err);
        }

        let res: mlua::Result<()> = (|| {
            let render_fn: Function = self.lua.globals().get("render")?;
            let ctx: Table = self.lua.create_table()?;
            ctx.set("width", width)?;
            ctx.set("height", height)?;
            ctx.set("reload_count", self.reload_count)?;
            render_fn.call::<()>(ctx)?;
            Ok(())
        })();

        if let Err(e) = res {
            let msg = format!("render error: {e}");
            tracing::error!("{msg}");
            self.last_error = Some(msg.clone());
            return error_draw_list(width, height, &msg);
        }

        self.draw_list.lock().clone()
    }
}

fn error_draw_list(width: f32, height: f32, err: &str) -> DrawList {
    let mut dl = DrawList { clear_color: Some(Rgba { r: 0.14, g: 0.06, b: 0.07, a: 1.0 }), commands: Vec::new() };
    dl.commands.push(DrawCmd::Rect {
        x: 24.0,
        y: 24.0,
        w: (width - 48.0).max(200.0),
        h: (height - 48.0).max(120.0),
        color: Rgba { r: 0.20, g: 0.08, b: 0.09, a: 1.0 },
        radius: 10.0,
    });
    dl.commands.push(DrawCmd::Text {
        x: 40.0,
        y: 44.0,
        text: "Luau UI Error (fix and save to hot-reload):".to_owned(),
        size: 15.0,
        color: Rgba { r: 1.0, g: 0.45, b: 0.45, a: 1.0 },
    });
    for (i, line) in err.lines().take(24).enumerate() {
        dl.commands.push(DrawCmd::Text {
            x: 40.0,
            y: 74.0 + i as f32 * 20.0,
            text: line.to_owned(),
            size: 13.0,
            color: Rgba { r: 0.96, g: 0.88, b: 0.88, a: 1.0 },
        });
    }
    dl
}

fn start_watcher(
    script_path: &Path,
    reload_pending: Arc<AtomicBool>,
    on_wake: Arc<dyn Fn() + Send + Sync>,
) -> Option<RecommendedWatcher> {
    let watch_dir = script_path.parent()?.to_path_buf();
    let mut watcher = notify::recommended_watcher(move |res: Result<Event, notify::Error>| {
        if let Ok(ev) = res {
            let is_luau = ev.paths.iter().any(|p| p.extension().is_some_and(|e| e == "luau" || e == "lua"));
            if is_luau {
                reload_pending.store(true, Ordering::Release);
                on_wake();
            }
        }
    })
    .ok()?;
    watcher.watch(&watch_dir, RecursiveMode::Recursive).ok()?;
    tracing::info!(dir = %watch_dir.display(), "watching Luau scripts for hot reload");
    Some(watcher)
}
