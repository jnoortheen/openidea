use crate::draw::{CursorKind, DrawCmd, DrawList, FontFamily, FontStyle, MenuItemSpec, Rgba, UiEvent, WindowSpec};
use crate::editor::{EditorDiagnostic, EditorManager};
use crate::platform::PlatformState;
use crate::platform::actions::ActionSpec;
use crate::platform::context::ContextValue;
use crate::platform::keymap::KeyStroke;
use crate::rpc::ServerClient;
use crate::workbench::{BackgroundTask, DockSide, EditorTab, StatusWidgetSpec, ToolWindowSpec, WorkbenchState};
use mlua::{Function, Lua, LuaSerdeExt, Table, Value as LuaValue};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use parking_lot::Mutex;
use serde_json::Value as JsonValue;
use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

const MODULE_CACHE_KEY: &str = "__OPENIDEA_MODULE_CACHE";

pub struct LuaUi {
    lua: Lua,
    script_path: PathBuf,
    draw_list: Arc<Mutex<DrawList>>,
    platform: Arc<Mutex<PlatformState>>,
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
        Self::new_for_window(script_path, project_root, runtime, server, on_wake, None, None)
    }

    pub fn new_for_window(
        script_path: PathBuf,
        project_root: PathBuf,
        runtime: tokio::runtime::Handle,
        server: Option<Arc<ServerClient>>,
        on_wake: Arc<dyn Fn() + Send + Sync>,
        window_id: Option<String>,
        shared_platform: Option<Arc<Mutex<PlatformState>>>,
    ) -> mlua::Result<Self> {
        let lua = Lua::new();
        let draw_list = Arc::new(Mutex::new(DrawList::default()));
        let reload_pending = Arc::new(AtomicBool::new(false));
        let lua_root = find_lua_root(&script_path);
        let start_time = Instant::now();
        let platform = shared_platform
            .unwrap_or_else(|| Arc::new(Mutex::new(PlatformState::new(&project_root.display().to_string()))));
        let workbench = Arc::new(Mutex::new(WorkbenchState::new()));
        let editors = Arc::new(Mutex::new(EditorManager::default()));

        // Persistent state table preserved across hot reloads.
        let state = lua.create_table()?;
        lua.globals().set("STATE", state)?;
        if let Some(win_id) = window_id {
            lua.globals().set("WINDOW_ID", win_id)?;
        } else {
            lua.globals().set("WINDOW_ID", "main")?;
        }

        // Module cache cleared on every hot reload.
        lua.set_named_registry_value(MODULE_CACHE_KEY, lua.create_table()?)?;
        install_require(&lua, lua_root)?;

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
                "rect_stroke",
                lua.create_function(
                    move |_,
                          (x, y, w, h, thickness, r, g, b, a, radius): (
                        f32,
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
                        dl.lock().commands.push(DrawCmd::RectStroke {
                            x,
                            y,
                            w,
                            h,
                            thickness: thickness.max(0.5),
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
                "line",
                lua.create_function(
                    move |_, (x1, y1, x2, y2, thickness, r, g, b, a): (f32, f32, f32, f32, f32, f32, f32, f32, f32)| {
                        dl.lock().commands.push(DrawCmd::Line {
                            x1,
                            y1,
                            x2,
                            y2,
                            thickness: thickness.max(0.5),
                            color: Rgba { r, g, b, a },
                        });
                        Ok(())
                    },
                )?,
            )?;
        }

        {
            let dl = draw_list.clone();
            ide.set(
                "squiggle",
                lua.create_function(move |_, (x, y, w, r, g, b, a): (f32, f32, f32, f32, f32, f32, f32)| {
                    dl.lock().commands.push(DrawCmd::Squiggle { x, y, w, color: Rgba { r, g, b, a } });
                    Ok(())
                })?,
            )?;
        }

        {
            let dl = draw_list.clone();
            ide.set(
                "text",
                lua.create_function(
                    move |_,
                          (x, y, text, size, r, g, b, a, opts): (
                        f32,
                        f32,
                        String,
                        f32,
                        f32,
                        f32,
                        f32,
                        f32,
                        Option<Table>,
                    )| {
                        let style = parse_font_style(opts.as_ref())?;
                        dl.lock().commands.push(DrawCmd::Text { x, y, text, size, color: Rgba { r, g, b, a }, style });
                        Ok(())
                    },
                )?,
            )?;
        }

        {
            let dl = draw_list.clone();
            ide.set(
                "icon",
                lua.create_function(move |_, (name, x, y, size, opts): (String, f32, f32, f32, Option<Table>)| {
                    let (tint, dark) = if let Some(t) = opts {
                        let dark = t.get::<Option<bool>>("dark")?.unwrap_or(false);
                        let tint = match (
                            t.get::<Option<f32>>("r")?,
                            t.get::<Option<f32>>("g")?,
                            t.get::<Option<f32>>("b")?,
                        ) {
                            (Some(r), Some(g), Some(b)) => {
                                let a = t.get::<Option<f32>>("a")?.unwrap_or(1.0);
                                Some(Rgba { r, g, b, a })
                            }
                            _ => None,
                        };
                        (tint, dark)
                    } else {
                        (None, false)
                    };
                    dl.lock().commands.push(DrawCmd::Icon { x, y, size, name, tint, dark });
                    Ok(())
                })?,
            )?;
        }

        ide.set(
            "register_svg",
            lua.create_function(|_, (name, svg_xml): (String, String)| {
                #[cfg(target_os = "macos")]
                {
                    crate::macos::icon_atlas::register_svg(name, svg_xml);
                }
                #[cfg(not(target_os = "macos"))]
                {
                    let _ = (name, svg_xml);
                }
                Ok(())
            })?,
        )?;

        {
            let dl = draw_list.clone();
            ide.set(
                "image",
                lua.create_function(
                    move |_, (path, x, y, w, h, opts): (String, f32, f32, f32, f32, Option<Table>)| {
                        let (opacity, radius) = if let Some(t) = opts {
                            (
                                t.get::<Option<f32>>("opacity")?.unwrap_or(1.0),
                                t.get::<Option<f32>>("radius")?.unwrap_or(0.0),
                            )
                        } else {
                            (1.0, 0.0)
                        };
                        dl.lock().commands.push(DrawCmd::Image { x, y, w, h, path, opacity, radius });
                        Ok(())
                    },
                )?,
            )?;
        }

        ide.set(
            "image_size",
            lua.create_function(|lua, path: String| {
                #[cfg(target_os = "macos")]
                let dims = crate::macos::image_cache::image_dimensions(&path);
                #[cfg(not(target_os = "macos"))]
                let dims = image::image_dimensions(&path).ok();
                match dims {
                    Some((w, h)) => {
                        let t = lua.create_table()?;
                        t.set("width", w)?;
                        t.set("height", h)?;
                        Ok(LuaValue::Table(t))
                    }
                    None => Ok(LuaValue::Nil),
                }
            })?,
        )?;

        ide.set("now_ms", lua.create_function(move |_, ()| Ok(start_time.elapsed().as_secs_f64() * 1000.0))?)?;

        {
            let rt = runtime.clone();
            let wake = on_wake.clone();
            let scheduled = Arc::new(AtomicBool::new(false));
            ide.set(
                "request_frame",
                lua.create_function(move |_, delay_ms: Option<u64>| {
                    if scheduled.swap(true, Ordering::AcqRel) {
                        return Ok(());
                    }
                    let delay = Duration::from_millis(delay_ms.unwrap_or(16).min(60_000));
                    let wake = wake.clone();
                    let scheduled = scheduled.clone();
                    rt.spawn(async move {
                        if !delay.is_zero() {
                            tokio::time::sleep(delay).await;
                        }
                        scheduled.store(false, Ordering::Release);
                        wake();
                    });
                    Ok(())
                })?,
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
            "utf16_to_byte",
            lua.create_function(|_, (s, utf16_col): (String, usize)| Ok(utf16_to_byte_offset(&s, utf16_col)))?,
        )?;

        ide.set(
            "byte_to_utf16",
            lua.create_function(|_, (s, byte_col): (String, usize)| Ok(byte_to_utf16_offset(&s, byte_col)))?,
        )?;

        ide.set(
            "char_width",
            lua.create_function(|_, size: f32| {
                // Menlo monospace horizontal advance ratio.
                Ok(size * 0.602_050_8)
            })?,
        )?;

        ide.set(
            "measure_text",
            lua.create_function(|_, (text, size, opts): (String, f32, Option<Table>)| {
                let style = parse_font_style(opts.as_ref())?;
                Ok(measure_text_width(&text, size, style))
            })?,
        )?;

        {
            let next_chan = Arc::new(AtomicU64::new(1));
            ide.set(
                "next_channel_id",
                lua.create_function(move |_, ()| Ok(next_chan.fetch_add(1, Ordering::Relaxed)))?,
            )?;
        }

        {
            let next_req = Arc::new(AtomicU64::new(1));
            ide.set(
                "next_request_id",
                lua.create_function(move |_, ()| Ok(next_req.fetch_add(1, Ordering::Relaxed)))?,
            )?;
        }

        {
            let srv = server.clone();
            let rt = runtime.clone();
            ide.set(
                "cancel_request",
                lua.create_function(move |_, req_id: u64| {
                    let Some(client) = &srv else {
                        return Ok(false);
                    };
                    let args = serde_json::json!({ "id": req_id });
                    Ok(rt.block_on(client.invoke("cancel_request", args)).is_ok())
                })?,
            )?;
        }

        ide.set(
            "set_cursor",
            lua.create_function(|_, kind: String| {
                let cursor = CursorKind::from_str_name(&kind);
                #[cfg(target_os = "macos")]
                {
                    crate::macos::set_cursor(cursor);
                }
                #[cfg(not(target_os = "macos"))]
                {
                    let _ = cursor;
                }
                Ok(())
            })?,
        )?;

        ide.set(
            "set_window_title",
            lua.create_function(|_, title: String| {
                #[cfg(target_os = "macos")]
                {
                    crate::macos::set_window_title(&title);
                }
                #[cfg(not(target_os = "macos"))]
                {
                    let _ = title;
                }
                Ok(())
            })?,
        )?;

        ide.set(
            "set_accessibility_label",
            lua.create_function(|_, label: String| {
                #[cfg(target_os = "macos")]
                {
                    crate::macos::set_accessibility_label(&label);
                }
                #[cfg(not(target_os = "macos"))]
                {
                    let _ = label;
                }
                Ok(())
            })?,
        )?;

        ide.set(
            "set_menu_bar",
            lua.create_function(|_, menus_tbl: Table| {
                let menus = parse_menu_items(&menus_tbl)?;
                #[cfg(target_os = "macos")]
                {
                    crate::macos::set_menu_bar(&menus);
                }
                #[cfg(not(target_os = "macos"))]
                {
                    let _ = menus;
                }
                Ok(())
            })?,
        )?;

        ide.set(
            "open_window",
            lua.create_function(|_, spec_tbl: Table| {
                let spec = WindowSpec {
                    id: spec_tbl.get::<String>("id")?,
                    title: spec_tbl.get::<Option<String>>("title")?.unwrap_or_else(|| "OpenIDEA".to_owned()),
                    width: spec_tbl.get::<Option<f32>>("width")?.unwrap_or(900.0),
                    height: spec_tbl.get::<Option<f32>>("height")?.unwrap_or(640.0),
                    entry: spec_tbl.get::<Option<String>>("entry")?,
                };
                #[cfg(target_os = "macos")]
                {
                    Ok(crate::macos::open_window(spec))
                }
                #[cfg(not(target_os = "macos"))]
                {
                    let _ = spec;
                    Ok(false)
                }
            })?,
        )?;

        ide.set(
            "close_window",
            lua.create_function(|_, id: String| {
                #[cfg(target_os = "macos")]
                {
                    Ok(crate::macos::close_window(&id))
                }
                #[cfg(not(target_os = "macos"))]
                {
                    let _ = id;
                    Ok(false)
                }
            })?,
        )?;

        ide.set(
            "focus_window",
            lua.create_function(|_, id: String| {
                #[cfg(target_os = "macos")]
                {
                    Ok(crate::macos::focus_window(&id))
                }
                #[cfg(not(target_os = "macos"))]
                {
                    let _ = id;
                    Ok(false)
                }
            })?,
        )?;

        ide.set(
            "desktop_invoke",
            lua.create_function(|lua, (cmd, args): (String, Option<LuaValue>)| {
                let json_args: JsonValue = match args {
                    Some(v) => lua.from_value(v)?,
                    None => JsonValue::Object(Default::default()),
                };
                match dispatch_desktop_command(&cmd, &json_args) {
                    Ok(val) => Ok((lua.to_value(&val)?, None::<String>)),
                    Err(e) => Ok((LuaValue::Nil, Some(e))),
                }
            })?,
        )?;

        ide.set(
            "open_file_dialog",
            lua.create_function(|lua, opts: Option<Table>| {
                let (title, dir, multiple, directories) = if let Some(t) = opts {
                    (
                        t.get::<Option<String>>("title")?,
                        t.get::<Option<String>>("directory")?,
                        t.get::<Option<bool>>("multiple")?.unwrap_or(false),
                        t.get::<Option<bool>>("directories")?.unwrap_or(false),
                    )
                } else {
                    (None, None, false, false)
                };
                #[cfg(target_os = "macos")]
                let paths = crate::macos::open_file_dialog(title.as_deref(), dir.as_deref(), multiple, directories);
                #[cfg(not(target_os = "macos"))]
                let paths: Vec<String> = {
                    let _ = (title, dir, multiple, directories);
                    Vec::new()
                };
                lua.to_value(&paths)
            })?,
        )?;

        ide.set(
            "save_file_dialog",
            lua.create_function(|_, opts: Option<Table>| {
                let (title, dir, default_name) = if let Some(t) = opts {
                    (
                        t.get::<Option<String>>("title")?,
                        t.get::<Option<String>>("directory")?,
                        t.get::<Option<String>>("default_name")?,
                    )
                } else {
                    (None, None, None)
                };
                #[cfg(target_os = "macos")]
                {
                    Ok(crate::macos::save_file_dialog(title.as_deref(), dir.as_deref(), default_name.as_deref()))
                }
                #[cfg(not(target_os = "macos"))]
                {
                    let _ = (title, dir, default_name);
                    Ok(None::<String>)
                }
            })?,
        )?;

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

        {
            let plat = platform.clone();
            ide.set(
                "clipboard_set",
                lua.create_function(move |_, text: String| {
                    plat.lock().client.push_clipboard(&text);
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
        }

        {
            let plat = platform.clone();
            ide.set(
                "clipboard_history",
                lua.create_function(move |lua, ()| lua.to_value(&plat.lock().client.clipboard_history()))?,
            )?;
        }

        // Phase 1: Rust-backed platform APIs (Theme, i18n, Context/when, Keymap, Actions, Client State)
        install_platform_apis(&lua, &ide, platform.clone(), on_wake.clone())?;

        // Phase 3: Rust-backed workbench state & contribution registries
        install_workbench_apis(&lua, &ide, workbench, start_time)?;

        // Phase 4: Rust-backed rope editor engine (reusing ide-text)
        install_editor_apis(&lua, &ide, editors)?;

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

        // Local filesystem helpers so the UI works immediately even without a running server.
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

        // Watch the Lua script's directory recursively for instant live hot-reload.
        let watcher = start_watcher(&script_path, reload_pending.clone(), on_wake);

        let mut ui = Self {
            lua,
            script_path,
            draw_list,
            platform,
            reload_pending,
            reload_count: 0,
            last_error: None,
            _watcher: watcher,
        };
        ui.reload();
        Ok(ui)
    }

    pub fn platform(&self) -> Arc<Mutex<PlatformState>> {
        self.platform.clone()
    }

    pub fn set_theme(&self, name: &str) {
        self.platform.lock().theme.set_theme(name);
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

        // Clear cached `require` modules so edits in any submodule take effect immediately.
        if let Ok(fresh_cache) = self.lua.create_table() {
            let _ = self.lua.set_named_registry_value(MODULE_CACHE_KEY, fresh_cache);
        }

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

fn install_platform_apis(
    lua: &Lua,
    ide: &Table,
    platform: Arc<Mutex<PlatformState>>,
    on_wake: Arc<dyn Fn() + Send + Sync>,
) -> mlua::Result<()> {
    // --- Theme & Design Tokens ---
    {
        let p = platform.clone();
        ide.set("theme_get", lua.create_function(move |_, ()| Ok(p.lock().theme.active_theme().to_owned()))?)?;
    }
    {
        let p = platform.clone();
        let wake = on_wake.clone();
        ide.set(
            "theme_set",
            lua.create_function(move |_, name: String| {
                {
                    let mut guard = p.lock();
                    guard.theme.set_theme(&name);
                    guard.client.set_theme(&name);
                }
                wake();
                Ok(())
            })?,
        )?;
    }
    {
        let p = platform.clone();
        ide.set("theme_is_dark", lua.create_function(move |_, ()| Ok(p.lock().theme.is_dark()))?)?;
    }
    {
        let p = platform.clone();
        ide.set(
            "theme_color",
            lua.create_function(move |lua, token: String| match p.lock().theme.color(&token) {
                Some(c) => {
                    let t = lua.create_table()?;
                    t.set(1, c.r)?;
                    t.set(2, c.g)?;
                    t.set(3, c.b)?;
                    t.set(4, c.a)?;
                    t.set("r", c.r)?;
                    t.set("g", c.g)?;
                    t.set("b", c.b)?;
                    t.set("a", c.a)?;
                    Ok(LuaValue::Table(t))
                }
                None => Ok(LuaValue::Nil),
            })?,
        )?;
    }
    {
        let p = platform.clone();
        ide.set("theme_metric", lua.create_function(move |_, token: String| Ok(p.lock().theme.metric(&token)))?)?;
    }
    {
        let p = platform.clone();
        ide.set(
            "theme_override",
            lua.create_function(move |_, (token, value): (String, String)| {
                p.lock().theme.set_override(token, value);
                Ok(())
            })?,
        )?;
    }
    {
        let p = platform.clone();
        ide.set(
            "theme_clear_overrides",
            lua.create_function(move |_, ()| {
                p.lock().theme.clear_overrides();
                Ok(())
            })?,
        )?;
    }
    {
        let p = platform.clone();
        ide.set("theme_zoom_get", lua.create_function(move |_, ()| Ok(p.lock().theme.zoom()))?)?;
    }
    {
        let p = platform.clone();
        let wake = on_wake.clone();
        ide.set(
            "theme_zoom_set",
            lua.create_function(move |_, z: f32| {
                {
                    let mut guard = p.lock();
                    guard.theme.set_zoom(z);
                    let clamped = guard.theme.zoom();
                    guard.client.set_zoom(clamped);
                }
                wake();
                Ok(())
            })?,
        )?;
    }
    {
        let p = platform.clone();
        ide.set(
            "theme_bg_image_set",
            lua.create_function(move |_, (path, opacity): (Option<String>, Option<f32>)| {
                p.lock().theme.set_background_image(path, opacity);
                Ok(())
            })?,
        )?;
    }
    {
        let p = platform.clone();
        ide.set(
            "theme_bg_image_get",
            lua.create_function(move |_, ()| {
                let guard = p.lock();
                let (path, op) = guard.theme.background_image();
                Ok((path.map(str::to_owned), op))
            })?,
        )?;
    }

    // --- i18n / Text Catalog ---
    {
        let p = platform.clone();
        ide.set(
            "t",
            lua.create_function(move |_, (key, params_tbl): (String, Option<Table>)| {
                let params: Option<HashMap<String, String>> = match params_tbl {
                    Some(t) => {
                        let mut m = HashMap::new();
                        for pair in t.pairs::<String, LuaValue>() {
                            let (k, v) = pair?;
                            let s = match v {
                                LuaValue::String(s) => s.to_str()?.to_owned(),
                                LuaValue::Integer(n) => n.to_string(),
                                LuaValue::Number(n) => n.to_string(),
                                LuaValue::Boolean(b) => b.to_string(),
                                _ => String::new(),
                            };
                            m.insert(k, s);
                        }
                        Some(m)
                    }
                    None => None,
                };
                Ok(p.lock().i18n.translate(&key, params.as_ref()))
            })?,
        )?;
    }
    {
        let p = platform.clone();
        ide.set("locale_get", lua.create_function(move |_, ()| Ok(p.lock().i18n.locale().to_owned()))?)?;
    }
    {
        let p = platform.clone();
        let wake = on_wake.clone();
        ide.set(
            "locale_set",
            lua.create_function(move |_, loc: String| {
                let ok = {
                    let mut guard = p.lock();
                    let ok = guard.i18n.set_locale(&loc);
                    if ok {
                        guard.client.set_locale(&loc);
                    }
                    ok
                };
                if ok {
                    wake();
                }
                Ok(ok)
            })?,
        )?;
    }

    // --- Context Keys & `when` clauses ---
    {
        let p = platform.clone();
        ide.set(
            "ctx_set",
            lua.create_function(move |lua, (key, val): (String, LuaValue)| {
                let jv: JsonValue = lua.from_value(val)?;
                p.lock().context.set(key, ContextValue::from_json(&jv));
                Ok(())
            })?,
        )?;
    }
    {
        let p = platform.clone();
        ide.set(
            "ctx_clear",
            lua.create_function(move |_, key: String| {
                p.lock().context.clear(&key);
                Ok(())
            })?,
        )?;
    }
    {
        let p = platform.clone();
        ide.set(
            "ctx_get",
            lua.create_function(move |lua, key: String| match p.lock().context.get(&key) {
                Some(v) => lua.to_value(&v.to_json()),
                None => Ok(LuaValue::Nil),
            })?,
        )?;
    }
    {
        let p = platform.clone();
        ide.set(
            "when",
            lua.create_function(move |_, expr: Option<String>| Ok(p.lock().context.eval_when(expr.as_deref())))?,
        )?;
    }

    // --- Keymap & Chord Dispatch ---
    {
        let p = platform.clone();
        ide.set(
            "keymap_bind",
            lua.create_function(move |_, (shortcut, action_id, when): (String, String, Option<String>)| {
                Ok(p.lock().keymap.bind(&shortcut, action_id, when))
            })?,
        )?;
    }
    {
        let p = platform.clone();
        ide.set(
            "keymap_clear_pending",
            lua.create_function(move |_, ()| {
                p.lock().keymap.clear_pending();
                Ok(())
            })?,
        )?;
    }
    {
        let p = platform.clone();
        ide.set(
            "keymap_dispatch",
            lua.create_function(move |lua, ev: Table| {
                let key = ev.get::<Option<String>>("key")?.unwrap_or_default();
                let key_code = ev.get::<Option<u16>>("key_code")?.unwrap_or(0);
                let cmd = ev.get::<Option<bool>>("cmd")?.unwrap_or(false);
                let ctrl = ev.get::<Option<bool>>("ctrl")?.unwrap_or(false);
                let alt = ev.get::<Option<bool>>("alt")?.unwrap_or(false);
                let shift = ev.get::<Option<bool>>("shift")?.unwrap_or(false);
                let stroke = KeyStroke::from_event(&key, key_code, cmd, ctrl, alt, shift);
                let mut guard = p.lock();
                let PlatformState { keymap, context, .. } = &mut *guard;
                let res = keymap.dispatch(stroke, context);
                lua.to_value(&res)
            })?,
        )?;
    }

    // --- Actions Registry ---
    {
        let p = platform.clone();
        ide.set(
            "action_register",
            lua.create_function(move |_, spec: Table| {
                let action = ActionSpec {
                    id: spec.get::<String>("id")?,
                    title: spec.get::<String>("title")?,
                    category: spec.get::<Option<String>>("category")?,
                    icon: spec.get::<Option<String>>("icon")?,
                    when: spec.get::<Option<String>>("when")?,
                };
                p.lock().actions.register(action);
                Ok(())
            })?,
        )?;
    }
    {
        let p = platform.clone();
        ide.set(
            "action_get",
            lua.create_function(move |lua, id: String| match p.lock().actions.get(&id) {
                Some(spec) => lua.to_value(spec),
                None => Ok(LuaValue::Nil),
            })?,
        )?;
    }
    {
        let p = platform.clone();
        ide.set(
            "action_is_enabled",
            lua.create_function(move |_, id: String| {
                let guard = p.lock();
                Ok(guard.actions.is_enabled(&id, &guard.context))
            })?,
        )?;
    }
    {
        let p = platform.clone();
        ide.set(
            "action_search",
            lua.create_function(move |lua, query: Option<String>| {
                let guard = p.lock();
                let matches = guard.actions.search(query.as_deref().unwrap_or(""), &guard.context);
                lua.to_value(&matches)
            })?,
        )?;
    }

    // --- Client State & Recent Projects ---
    {
        let p = platform.clone();
        ide.set(
            "client_get",
            lua.create_function(move |lua, key: String| match p.lock().client.get_kv(&key) {
                Some(v) => lua.to_value(v),
                None => Ok(LuaValue::Nil),
            })?,
        )?;
    }
    {
        let p = platform.clone();
        ide.set(
            "client_set",
            lua.create_function(move |lua, (key, val): (String, LuaValue)| {
                let jv: JsonValue = lua.from_value(val)?;
                p.lock().client.set_kv(key, jv);
                Ok(())
            })?,
        )?;
    }
    {
        ide.set(
            "recent_projects",
            lua.create_function(move |lua, ()| lua.to_value(platform.lock().client.recent_projects()))?,
        )?;
    }

    Ok(())
}

fn install_workbench_apis(
    lua: &Lua,
    ide: &Table,
    wb: Arc<Mutex<WorkbenchState>>,
    start_time: Instant,
) -> mlua::Result<()> {
    {
        let w = wb.clone();
        ide.set("wb_snapshot", lua.create_function(move |lua, ()| lua.to_value(&w.lock().snapshot()))?)?;
    }
    {
        let w = wb.clone();
        ide.set(
            "wb_register_tool_window",
            lua.create_function(move |_, spec: Table| {
                w.lock().register_tool_window(ToolWindowSpec {
                    id: spec.get::<String>("id")?,
                    title: spec.get::<String>("title")?,
                    icon: spec.get::<Option<String>>("icon")?.unwrap_or_else(|| "toolwindows/project".to_owned()),
                    side: DockSide::from_str_name(&spec.get::<Option<String>>("side")?.unwrap_or_default()),
                    badge: spec.get::<Option<String>>("badge")?,
                    order: spec.get::<Option<i32>>("order")?.unwrap_or(50),
                });
                Ok(())
            })?,
        )?;
    }
    {
        let w = wb.clone();
        ide.set(
            "wb_toggle_tool_window",
            lua.create_function(move |_, id: String| {
                w.lock().toggle_tool_window(&id);
                Ok(())
            })?,
        )?;
    }
    {
        let w = wb.clone();
        ide.set(
            "wb_set_badge",
            lua.create_function(move |_, (id, badge): (String, Option<String>)| {
                w.lock().set_tool_window_badge(&id, badge);
                Ok(())
            })?,
        )?;
    }
    {
        let w = wb.clone();
        ide.set(
            "wb_toggle_maximize",
            lua.create_function(move |_, id: String| {
                w.lock().toggle_maximize_tool_window(&id);
                Ok(())
            })?,
        )?;
    }
    {
        let w = wb.clone();
        ide.set(
            "wb_set_status_widget",
            lua.create_function(move |_, spec: Table| {
                w.lock().upsert_status_widget(StatusWidgetSpec {
                    id: spec.get::<String>("id")?,
                    text: spec.get::<String>("text")?,
                    icon: spec.get::<Option<String>>("icon")?,
                    align_right: spec.get::<Option<bool>>("align_right")?.unwrap_or(true),
                    tooltip: spec.get::<Option<String>>("tooltip")?,
                    priority: spec.get::<Option<i32>>("priority")?.unwrap_or(50),
                });
                Ok(())
            })?,
        )?;
    }
    {
        let w = wb.clone();
        ide.set(
            "wb_set_task",
            lua.create_function(move |_, spec: Table| {
                w.lock().upsert_task(BackgroundTask {
                    id: spec.get::<String>("id")?,
                    title: spec.get::<String>("title")?,
                    progress: spec.get::<Option<f32>>("progress")?,
                    cancellable: spec.get::<Option<bool>>("cancellable")?.unwrap_or(false),
                });
                Ok(())
            })?,
        )?;
    }
    {
        let w = wb.clone();
        ide.set(
            "wb_finish_task",
            lua.create_function(move |_, id: String| {
                w.lock().finish_task(&id);
                Ok(())
            })?,
        )?;
    }
    {
        let w = wb.clone();
        ide.set(
            "wb_notify",
            lua.create_function(move |_, (level, title, message): (String, String, String)| {
                let now = start_time.elapsed().as_secs_f64() * 1000.0;
                Ok(w.lock().notify(&level, &title, &message, now))
            })?,
        )?;
    }
    {
        let w = wb.clone();
        ide.set(
            "wb_dismiss_notification",
            lua.create_function(move |_, id: u64| {
                w.lock().dismiss_notification(id);
                Ok(())
            })?,
        )?;
    }
    {
        let w = wb.clone();
        ide.set(
            "wb_set_view_mode",
            lua.create_function(move |_, mode: String| {
                w.lock().set_view_mode(&mode);
                Ok(())
            })?,
        )?;
    }
    {
        let w = wb.clone();
        ide.set(
            "wb_open_tab",
            lua.create_function(move |_, (tab_tbl, group_id): (Table, Option<String>)| {
                let path = tab_tbl.get::<String>("path")?;
                let id = tab_tbl.get::<Option<String>>("id")?.unwrap_or_else(|| path.clone());
                let title = tab_tbl.get::<Option<String>>("title")?.unwrap_or_else(|| {
                    Path::new(&path)
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| path.clone())
                });
                w.lock().open_tab(
                    EditorTab {
                        id,
                        path,
                        title,
                        kind: tab_tbl.get::<Option<String>>("kind")?.unwrap_or_else(|| "code".to_owned()),
                        dirty: tab_tbl.get::<Option<bool>>("dirty")?.unwrap_or(false),
                        pinned: tab_tbl.get::<Option<bool>>("pinned")?.unwrap_or(false),
                        color: tab_tbl.get::<Option<String>>("color")?,
                    },
                    group_id.as_deref(),
                );
                Ok(())
            })?,
        )?;
    }
    {
        let w = wb.clone();
        ide.set(
            "wb_close_tab",
            lua.create_function(move |_, (tab_id, group_id): (String, Option<String>)| {
                w.lock().close_tab(&tab_id, group_id.as_deref());
                Ok(())
            })?,
        )?;
    }
    {
        let w = wb.clone();
        ide.set(
            "wb_toggle_pin_tab",
            lua.create_function(move |_, tab_id: String| {
                w.lock().toggle_pin_tab(&tab_id);
                Ok(())
            })?,
        )?;
    }
    {
        let w = wb.clone();
        ide.set(
            "wb_set_tab_color",
            lua.create_function(move |_, (tab_id, color): (String, Option<String>)| {
                w.lock().set_tab_color(&tab_id, color);
                Ok(())
            })?,
        )?;
    }
    {
        let w = wb.clone();
        ide.set(
            "wb_set_tab_dirty",
            lua.create_function(move |_, (tab_id, dirty): (String, bool)| {
                w.lock().set_tab_dirty(&tab_id, dirty);
                Ok(())
            })?,
        )?;
    }
    {
        let w = wb.clone();
        ide.set(
            "wb_split_editor",
            lua.create_function(move |_, direction: String| {
                w.lock().split_editor(&direction);
                Ok(())
            })?,
        )?;
    }
    {
        let w = wb.clone();
        ide.set("wb_go_back", lua.create_function(move |_, ()| Ok(w.lock().go_back()))?)?;
    }
    {
        let w = wb.clone();
        ide.set("wb_go_forward", lua.create_function(move |_, ()| Ok(w.lock().go_forward()))?)?;
    }
    Ok(())
}

fn install_editor_apis(lua: &Lua, ide: &Table, editors: Arc<Mutex<EditorManager>>) -> mlua::Result<()> {
    {
        let e = editors.clone();
        ide.set(
            "ed_open",
            lua.create_function(move |lua, (id, path, text): (String, String, String)| {
                let info = e.lock().open(id, path, &text);
                lua.to_value(&info)
            })?,
        )?;
    }
    {
        let e = editors.clone();
        ide.set("ed_close", lua.create_function(move |_, id: String| Ok(e.lock().close(&id)))?)?;
    }
    {
        let e = editors.clone();
        ide.set(
            "ed_info",
            lua.create_function(move |lua, id: String| match e.lock().get(&id) {
                Some(buf) => lua.to_value(&buf.info()),
                None => Ok(LuaValue::Nil),
            })?,
        )?;
    }
    {
        let e = editors.clone();
        ide.set(
            "ed_visible_lines",
            lua.create_function(move |lua, (id, start, end): (String, u32, u32)| match e.lock().get(&id) {
                Some(buf) => lua.to_value(&buf.visible_lines(start, end)),
                None => lua.to_value(&Vec::<u32>::new()),
            })?,
        )?;
    }
    {
        let e = editors.clone();
        ide.set(
            "ed_text_for_save",
            lua.create_function(move |_, id: String| Ok(e.lock().get(&id).map(|b| b.text_for_save())))?,
        )?;
    }
    {
        let e = editors.clone();
        ide.set(
            "ed_mark_saved",
            lua.create_function(move |_, id: String| {
                if let Some(buf) = e.lock().get_mut(&id) {
                    buf.mark_saved();
                }
                Ok(())
            })?,
        )?;
    }
    {
        let e = editors.clone();
        ide.set(
            "ed_set_cursor",
            lua.create_function(move |_, (id, line, col, extend): (String, u32, u32, Option<bool>)| {
                if let Some(buf) = e.lock().get_mut(&id) {
                    buf.set_cursor(ide_core::Pos::new(line, col), extend.unwrap_or(false));
                }
                Ok(())
            })?,
        )?;
    }
    {
        let e = editors.clone();
        ide.set(
            "ed_add_cursor",
            lua.create_function(move |_, (id, line, col): (String, u32, u32)| {
                if let Some(buf) = e.lock().get_mut(&id) {
                    buf.add_cursor(ide_core::Pos::new(line, col));
                }
                Ok(())
            })?,
        )?;
    }
    {
        let e = editors.clone();
        ide.set(
            "ed_select_all",
            lua.create_function(move |_, id: String| {
                if let Some(buf) = e.lock().get_mut(&id) {
                    buf.select_all();
                }
                Ok(())
            })?,
        )?;
    }
    {
        let e = editors.clone();
        ide.set(
            "ed_selected_text",
            lua.create_function(move |_, id: String| {
                Ok(e.lock().get(&id).map(|b| b.selected_text()).unwrap_or_default())
            })?,
        )?;
    }
    {
        let e = editors.clone();
        ide.set(
            "ed_move_cursor",
            lua.create_function(move |_, (id, dir, extend): (String, String, Option<bool>)| {
                if let Some(buf) = e.lock().get_mut(&id) {
                    buf.move_cursor(&dir, extend.unwrap_or(false));
                }
                Ok(())
            })?,
        )?;
    }
    {
        let e = editors.clone();
        ide.set(
            "ed_delete_forward",
            lua.create_function(move |_, id: String| {
                if let Some(buf) = e.lock().get_mut(&id) {
                    buf.delete_forward();
                }
                Ok(())
            })?,
        )?;
    }
    {
        let e = editors.clone();
        ide.set(
            "ed_insert",
            lua.create_function(move |_, (id, text): (String, String)| {
                if let Some(buf) = e.lock().get_mut(&id) {
                    buf.insert_text(&text);
                }
                Ok(())
            })?,
        )?;
    }
    {
        let e = editors.clone();
        ide.set(
            "ed_newline",
            lua.create_function(move |_, id: String| {
                if let Some(buf) = e.lock().get_mut(&id) {
                    buf.insert_newline_auto_indent();
                }
                Ok(())
            })?,
        )?;
    }
    {
        let e = editors.clone();
        ide.set(
            "ed_backspace",
            lua.create_function(move |_, id: String| {
                if let Some(buf) = e.lock().get_mut(&id) {
                    buf.backspace();
                }
                Ok(())
            })?,
        )?;
    }
    {
        let e = editors.clone();
        ide.set(
            "ed_undo",
            lua.create_function(move |_, id: String| Ok(e.lock().get_mut(&id).is_some_and(|b| b.undo())))?,
        )?;
    }
    {
        let e = editors.clone();
        ide.set(
            "ed_redo",
            lua.create_function(move |_, id: String| Ok(e.lock().get_mut(&id).is_some_and(|b| b.redo())))?,
        )?;
    }
    {
        let e = editors.clone();
        ide.set(
            "ed_toggle_comment",
            lua.create_function(move |_, id: String| {
                if let Some(buf) = e.lock().get_mut(&id) {
                    buf.toggle_line_comment();
                }
                Ok(())
            })?,
        )?;
    }
    {
        let e = editors.clone();
        ide.set(
            "ed_duplicate_line",
            lua.create_function(move |_, id: String| {
                if let Some(buf) = e.lock().get_mut(&id) {
                    buf.duplicate_line();
                }
                Ok(())
            })?,
        )?;
    }
    {
        let e = editors.clone();
        ide.set(
            "ed_toggle_breakpoint",
            lua.create_function(move |_, (id, line): (String, u32)| {
                Ok(e.lock().get_mut(&id).is_some_and(|b| b.toggle_breakpoint(line)))
            })?,
        )?;
    }
    {
        let e = editors.clone();
        ide.set(
            "ed_toggle_fold",
            lua.create_function(move |_, (id, line): (String, u32)| {
                Ok(e.lock().get_mut(&id).is_some_and(|b| b.toggle_fold(line)))
            })?,
        )?;
    }
    {
        let e = editors.clone();
        ide.set(
            "ed_set_diagnostics",
            lua.create_function(move |lua, (id, diags_val): (String, LuaValue)| {
                let diags: Vec<EditorDiagnostic> = lua.from_value(diags_val)?;
                if let Some(buf) = e.lock().get_mut(&id) {
                    buf.diagnostics = diags;
                }
                Ok(())
            })?,
        )?;
    }
    {
        let e = editors.clone();
        ide.set(
            "ed_get_diagnostics",
            lua.create_function(move |lua, id: String| match e.lock().get(&id) {
                Some(buf) => lua.to_value(&buf.diagnostics),
                None => lua.to_value(&Vec::<EditorDiagnostic>::new()),
            })?,
        )?;
    }
    {
        let e = editors.clone();
        ide.set(
            "ed_set_git_marks",
            lua.create_function(move |lua, (id, marks_val): (String, LuaValue)| {
                let marks: HashMap<u32, String> = lua.from_value(marks_val)?;
                if let Some(buf) = e.lock().get_mut(&id) {
                    buf.git_marks = marks;
                }
                Ok(())
            })?,
        )?;
    }
    {
        let e = editors.clone();
        ide.set(
            "ed_find",
            lua.create_function(move |lua, (id, query, case_sensitive): (String, String, Option<bool>)| {
                match e.lock().get(&id) {
                    Some(buf) => lua.to_value(&buf.find_all(&query, case_sensitive.unwrap_or(false))),
                    None => lua.to_value(&Vec::<u32>::new()),
                }
            })?,
        )?;
    }
    Ok(())
}

fn parse_font_style(opts: Option<&Table>) -> mlua::Result<FontStyle> {
    let Some(t) = opts else {
        return Ok(FontStyle::default());
    };
    let family = match t.get::<Option<String>>("font")?.as_deref() {
        Some("ui") | Some("sans") => FontFamily::Ui,
        _ => FontFamily::Mono,
    };
    let bold = t.get::<Option<bool>>("bold")?.unwrap_or(false);
    let italic = t.get::<Option<bool>>("italic")?.unwrap_or(false);
    Ok(FontStyle { family, bold, italic })
}

fn parse_menu_items(tbl: &Table) -> mlua::Result<Vec<MenuItemSpec>> {
    let mut out = Vec::new();
    for pair in tbl.clone().sequence_values::<Table>() {
        let t = pair?;
        let separator = t.get::<Option<bool>>("separator")?.unwrap_or(false);
        let submenu = match t.get::<Option<Table>>("submenu")? {
            Some(sub) => parse_menu_items(&sub)?,
            None => Vec::new(),
        };
        out.push(MenuItemSpec {
            id: t.get::<Option<String>>("id")?.unwrap_or_default(),
            title: t.get::<Option<String>>("title")?.unwrap_or_default(),
            key: t.get::<Option<String>>("key")?.unwrap_or_default(),
            cmd: t.get::<Option<bool>>("cmd")?.unwrap_or(false),
            shift: t.get::<Option<bool>>("shift")?.unwrap_or(false),
            alt: t.get::<Option<bool>>("alt")?.unwrap_or(false),
            ctrl: t.get::<Option<bool>>("ctrl")?.unwrap_or(false),
            enabled: t.get::<Option<bool>>("enabled")?.unwrap_or(true),
            separator,
            submenu,
        });
    }
    Ok(out)
}

fn dispatch_desktop_command(cmd: &str, args: &JsonValue) -> Result<JsonValue, String> {
    match cmd {
        "open_external_url" => {
            let url = args.get("url").and_then(|v| v.as_str()).ok_or("missing 'url'")?;
            if !url.starts_with("http://") && !url.starts_with("https://") && !url.starts_with("mailto:") {
                return Err("unsupported URL scheme".to_owned());
            }
            #[cfg(target_os = "macos")]
            {
                std::process::Command::new("open").arg(url).spawn().map_err(|e| e.to_string())?;
            }
            Ok(JsonValue::Bool(true))
        }
        "reveal_in_finder" => {
            let path = args.get("path").and_then(|v| v.as_str()).ok_or("missing 'path'")?;
            #[cfg(target_os = "macos")]
            {
                std::process::Command::new("open").args(["-R", path]).spawn().map_err(|e| e.to_string())?;
            }
            Ok(JsonValue::Bool(true))
        }
        "platform_info" => Ok(serde_json::json!({
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "frontend": "metal-luau",
        })),
        _ => Err(format!("unknown desktop command '{cmd}'")),
    }
}

fn measure_text_width(text: &str, size_pt: f32, style: FontStyle) -> f32 {
    #[cfg(target_os = "macos")]
    {
        crate::macos::glyph_atlas::measure_text(text, size_pt, style)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = style;
        text.chars().count() as f32 * size_pt * 0.602_050_8
    }
}

pub fn utf16_to_byte_offset(s: &str, utf16_col: usize) -> usize {
    let mut u16_pos = 0usize;
    for (byte_idx, ch) in s.char_indices() {
        if u16_pos >= utf16_col {
            return byte_idx;
        }
        u16_pos += ch.len_utf16();
    }
    s.len()
}

pub fn byte_to_utf16_offset(s: &str, byte_col: usize) -> usize {
    let clamped = byte_col.min(s.len());
    let mut u16_pos = 0usize;
    for (byte_idx, ch) in s.char_indices() {
        if byte_idx >= clamped {
            break;
        }
        u16_pos += ch.len_utf16();
    }
    u16_pos
}

fn find_lua_root(script_path: &Path) -> PathBuf {
    let base = script_path.parent().unwrap_or_else(|| Path::new("."));
    let mut cur = base;
    for _ in 0..3 {
        if cur.join("init.luau").is_file() {
            return cur.to_path_buf();
        }
        let Some(parent) = cur.parent() else {
            break;
        };
        cur = parent;
    }
    base.to_path_buf()
}

fn resolve_module_path(lua_root: &Path, name: &str) -> Result<PathBuf, String> {
    let normalized = name.replace('.', "/");
    let rel = Path::new(&normalized);
    if rel.is_absolute()
        || rel.components().any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_)))
    {
        return Err(format!("invalid module path '{name}'"));
    }

    let candidates = [
        lua_root.join(format!("{normalized}.luau")),
        lua_root.join(format!("{normalized}.lua")),
        lua_root.join(&normalized).join("init.luau"),
        lua_root.join(&normalized).join("init.lua"),
    ];
    for cand in &candidates {
        if cand.is_file() {
            return Ok(cand.clone());
        }
    }
    Err(format!("module '{name}' not found under {}", lua_root.display()))
}

fn install_require(lua: &Lua, lua_root: PathBuf) -> mlua::Result<()> {
    let in_progress: Arc<Mutex<HashSet<String>>> = Arc::new(Mutex::new(HashSet::new()));
    let require_fn = lua.create_function(move |lua, name: String| {
        let cache: Table = lua.named_registry_value(MODULE_CACHE_KEY)?;
        let cached: LuaValue = cache.get(name.as_str())?;
        if cached != LuaValue::Nil {
            return Ok(cached);
        }

        let path = resolve_module_path(&lua_root, &name).map_err(mlua::Error::external)?;
        let key = path.display().to_string();

        {
            let mut active = in_progress.lock();
            if !active.insert(key.clone()) {
                return Err(mlua::Error::external(format!("circular require detected for '{name}'")));
            }
        }

        let result = (|| -> mlua::Result<LuaValue> {
            let src = std::fs::read_to_string(&path).map_err(mlua::Error::external)?;
            let val: LuaValue = lua.load(&src).set_name(key.clone()).eval()?;
            let stored = if val == LuaValue::Nil { LuaValue::Boolean(true) } else { val };
            cache.set(name.as_str(), stored.clone())?;
            Ok(stored)
        })();

        in_progress.lock().remove(&key);
        result
    })?;

    lua.globals().set("require", require_fn)?;
    Ok(())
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
        style: FontStyle::default(),
    });
    for (i, line) in err.lines().take(24).enumerate() {
        dl.commands.push(DrawCmd::Text {
            x: 40.0,
            y: 74.0 + i as f32 * 20.0,
            text: line.to_owned(),
            size: 13.0,
            color: Rgba { r: 0.96, g: 0.88, b: 0.88, a: 1.0 },
            style: FontStyle::default(),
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("openidea-metal-test-{name}-{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn utf16_offset_roundtrip_handles_multibyte_and_emoji() {
        let s = "a😀bé";
        // 'a' (1B, 1u16), '😀' (4B, 2u16), 'b' (1B, 1u16), 'é' (2B, 1u16)
        assert_eq!(utf16_to_byte_offset(s, 0), 0);
        assert_eq!(utf16_to_byte_offset(s, 1), 1);
        assert_eq!(utf16_to_byte_offset(s, 3), 5);
        assert_eq!(utf16_to_byte_offset(s, 4), 6);
        assert_eq!(utf16_to_byte_offset(s, 5), 8);

        assert_eq!(byte_to_utf16_offset(s, 0), 0);
        assert_eq!(byte_to_utf16_offset(s, 1), 1);
        assert_eq!(byte_to_utf16_offset(s, 5), 3);
        assert_eq!(byte_to_utf16_offset(s, 6), 4);
        assert_eq!(byte_to_utf16_offset(s, 8), 5);
    }

    #[test]
    fn require_loads_caches_and_reloads_submodules_preserving_state() {
        let dir = make_temp_dir("require");
        let ui_dir = dir.join("ui");
        std::fs::create_dir_all(&ui_dir).unwrap();

        let mod_path = ui_dir.join("badge.luau");
        std::fs::write(&mod_path, "return { label = 'v1' }\n").unwrap();

        let init_path = dir.join("init.luau");
        std::fs::write(
            &init_path,
            r#"
local badge = require("ui/badge")
STATE.counter = (STATE.counter or 0) + 1
function render(ctx)
    ide.clear(0, 0, 0, 1)
    ide.rect_stroke(1, 2, 30, 40, 2, 1, 1, 1, 1, 4)
    ide.line(0, 0, 10, 10, 1, 1, 0, 0, 1)
    ide.squiggle(4, 20, 40, 1, 0, 0, 1)
    ide.text(5, 6, badge.label .. ":" .. tostring(STATE.counter), 13, 1, 1, 1, 1, { font = "ui", bold = true })
end
"#,
        )
        .unwrap();

        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let mut ui = LuaUi::new(init_path, dir.clone(), rt.handle().clone(), None, Arc::new(|| {})).unwrap();

        let dl1 = ui.render(400.0, 300.0);
        assert!(
            matches!(dl1.commands[0], DrawCmd::RectStroke { thickness, radius, .. } if thickness == 2.0 && radius == 4.0)
        );
        assert!(matches!(dl1.commands[1], DrawCmd::Line { .. }));
        assert!(matches!(dl1.commands[2], DrawCmd::Squiggle { .. }));
        match &dl1.commands[3] {
            DrawCmd::Text { text, style, .. } => {
                assert_eq!(text, "v1:1");
                assert_eq!(style.family, FontFamily::Ui);
                assert!(style.bold);
                assert!(!style.italic);
            }
            other => panic!("expected Text, got {other:?}"),
        }

        // Edit submodule and hot-reload: module cache clears, STATE persists.
        std::fs::write(&mod_path, "return { label = 'v2' }\n").unwrap();
        ui.reload();
        let dl2 = ui.render(400.0, 300.0);
        match &dl2.commands[3] {
            DrawCmd::Text { text, .. } => assert_eq!(text, "v2:2"),
            other => panic!("expected Text, got {other:?}"),
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn require_rejects_path_traversal() {
        let dir = make_temp_dir("traversal");
        assert!(resolve_module_path(&dir, "../secret").is_err());
        assert!(resolve_module_path(&dir, "/etc/passwd").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn headless_render_snapshot_of_prototype_init_luau() {
        let init_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("lua/init.luau");
        let project_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let mut ui = LuaUi::new(init_path, project_root, rt.handle().clone(), None, Arc::new(|| {})).unwrap();

        let dl = ui.render(1180.0, 760.0);
        assert!(ui.last_error.is_none(), "unexpected Luau error: {:?}", ui.last_error);
        assert!(dl.clear_color.is_some());
        assert!(dl.commands.len() > 10, "expected rich draw list, got {} cmds", dl.commands.len());

        // Exercise event dispatch headlessly (hover, click, theme toggle Cmd+T).
        ui.on_event(&UiEvent::MouseMove { x: 100.0, y: 100.0 });
        ui.on_event(&UiEvent::KeyDown {
            key: "t".to_owned(),
            text: "t".to_owned(),
            key_code: 17,
            cmd: true,
            ctrl: false,
            alt: false,
            shift: false,
        });
        let dl_dark = ui.render(1180.0, 760.0);
        assert!(ui.last_error.is_none(), "unexpected Luau error after events: {:?}", ui.last_error);
        assert_ne!(dl.clear_color, dl_dark.clear_color, "Cmd+T should switch theme clear color");
    }

    #[test]
    fn desktop_invoke_platform_info_and_frame_timer_work() {
        let dir = make_temp_dir("desktop");
        let init_path = dir.join("init.luau");
        std::fs::write(
            &init_path,
            r#"
local info, err = ide.desktop_invoke("platform_info")
assert(err == nil, tostring(err))
assert(info.frontend == "metal-luau")
assert(ide.now_ms() >= 0)
ide.request_frame(0)
function render(ctx)
    ide.clear(0.1, 0.2, 0.3, 1.0)
    ide.image("/tmp/nonexistent.png", 10, 20, 100, 80, { opacity = 0.5, radius = 6 })
end
"#,
        )
        .unwrap();

        let woke = Arc::new(AtomicBool::new(false));
        let woke_cb = woke.clone();
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
        let mut ui = LuaUi::new(
            init_path,
            dir.clone(),
            rt.handle().clone(),
            None,
            Arc::new(move || woke_cb.store(true, Ordering::Release)),
        )
        .unwrap();

        let dl = ui.render(800.0, 600.0);
        assert!(ui.last_error.is_none(), "unexpected error: {:?}", ui.last_error);
        assert!(matches!(dl.commands[0], DrawCmd::Image { opacity, radius, .. } if opacity == 0.5 && radius == 6.0));
        std::thread::sleep(Duration::from_millis(25));
        assert!(woke.load(Ordering::Acquire), "request_frame should trigger wake callback");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn phase1_platform_apis_work_from_luau() {
        let dir = make_temp_dir("phase1");
        let init_path = dir.join("init.luau");
        std::fs::write(
            &init_path,
            r#"
-- Theme tokens from real src/styles/tokens.css
assert(ide.theme_get() == "light")
local bg = ide.theme_color("--bg-app")
assert(bg ~= nil and bg.r > 0.8)
assert(ide.theme_metric("--space-2") == 8)

-- i18n from real src/platform/locales/text/en.json
assert(ide.t("Last update: {time}", { time = "now" }) == "Last update: now")

-- Context keys & when
ide.ctx_set("editorFocus", true)
assert(ide.when("editorFocus") == true)
assert(ide.when("!editorFocus") == false)

-- Actions + Keymap dispatch
ide.action_register({ id = "file.save", title = "Save File", category = "File", when = "editorFocus" })
assert(ide.action_is_enabled("file.save") == true)
local found = ide.action_search("save")
assert(#found == 1 and found[1].id == "file.save")
local km = ide.keymap_dispatch({ key = "s", key_code = 1, cmd = true })
assert(km.status == "matched" and km.action_id == "file.save")

function render(ctx)
    ide.clear(bg.r, bg.g, bg.b, bg.a)
end
"#,
        )
        .unwrap();

        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let mut ui = LuaUi::new(init_path, dir.clone(), rt.handle().clone(), None, Arc::new(|| {})).unwrap();
        let dl = ui.render(800.0, 600.0);
        assert!(ui.last_error.is_none(), "Phase 1 Luau test failed: {:?}", ui.last_error);
        assert!(dl.clear_color.is_some());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn phase2_design_system_primitives_render_and_interact_headlessly() {
        let lua_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("lua");
        let tmp_script = lua_dir.join("_phase2_test_harness.luau");
        std::fs::write(
            &tmp_script,
            r##"
local UI = require("ui")

local split_state = { ratio = 0.25 }
local tree_state = { scroll_y = 0, selected_index = 1 }
local input_state = { value = "hello", focused = true }
local slider_state = { dragging = false }
local picker_state = { query = { value = "", focused = true }, list = { scroll_y = 0, selected_index = 1 } }
local console_state = { scroll_y = 0 }

local roots = {
    { id = "src", label = "src", is_dir = true, expanded = true, children = {
        { id = "main.rs", label = "main.rs", icon = "general/search" },
    }},
}

function render(ctx)
    local p = UI.palette()
    ide.clear(p.bg_app.r, p.bg_app.g, p.bg_app.b, 1.0)

    local mouse = { x = 40, y = 40, clicked = false, down = false, up = false }
    local left, right = UI.split_pane(0, 0, ctx.width, ctx.height, { direction = "horizontal" }, split_state, mouse)
    UI.virtual_tree(left.x, left.y, left.w, left.h, roots, tree_state, {}, mouse)

    UI.tabs(right.x, right.y, right.w, 32, {
        { id = "a", title = "main.rs", dirty = true },
        { id = "b", title = "lib.rs" },
    }, "a", mouse)
    UI.breadcrumbs(right.x, right.y + 34, right.w, 22, { "src", "main.rs" }, mouse)

    UI.button(right.x + 10, right.y + 64, 96, 28, { label = "Run", variant = "primary", icon = "general/search" }, mouse)
    UI.input(right.x + 120, right.y + 64, 200, 28, input_state, { placeholder = "Type..." }, mouse)
    UI.checkbox(right.x + 10, right.y + 100, "Wrap lines", true, mouse)
    UI.select(right.x + 140, right.y + 100, 140, 26, "Islands Light", mouse)
    UI.slider(right.x + 300, right.y + 100, 120, 26, 0.5, slider_state, mouse)
    UI.chip(right.x + 10, right.y + 134, "Rust")
    UI.kbd(right.x + 70, right.y + 134, "Cmd+P")

    UI.output_console(right.x + 10, right.y + 170, 360, 120, {
        "\27[32mCompiling\27[0m ide-metal-ui",
        "\27[31merror\27[0m: sample diagnostic",
    }, console_state, { find_query = "error" })
    UI.markdown_view(right.x + 380, right.y + 170, 300, 120, "# Title\n- item\n```\ncode()\n```", 0)

    UI.menu(200, 200, 180, {
        { id = "copy", label = "Copy", shortcut = "Cmd+C" },
        { separator = true },
        { id = "paste", label = "Paste", shortcut = "Cmd+V" },
    }, ctx.width, ctx.height, mouse)
    UI.dialog(ctx.width, ctx.height, {
        title = "Settings",
        actions = { { id = "cancel", label = "Cancel" }, { id = "ok", label = "OK", primary = true } },
    }, mouse)
    UI.picker_popup(ctx.width, ctx.height, { placeholder = "Go to file..." }, {
        { id = "1", label = "init.luau", secondary = "crates/ide-metal-ui/lua" },
    }, picker_state, mouse)
    UI.tooltip(120, 120, "Run tests", ctx.width, ctx.height)
end
"##,
        )
        .unwrap();

        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let res = (|| {
            let mut ui = LuaUi::new(tmp_script.clone(), lua_dir.clone(), rt.handle().clone(), None, Arc::new(|| {}))?;
            let dl = ui.render(1200.0, 800.0);
            assert!(ui.last_error.is_none(), "Phase 2 UI render error: {:?}", ui.last_error);
            assert!(dl.commands.len() > 60, "expected rich UI draw list, got {}", dl.commands.len());
            Ok::<(), mlua::Error>(())
        })();

        let _ = std::fs::remove_file(&tmp_script);
        res.unwrap();
    }

    #[test]
    fn phase3_workbench_shell_and_aux_windows_render_headlessly() {
        let lua_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("lua");
        let tmp_script = lua_dir.join("_phase3_test_harness.luau");
        std::fs::write(
            &tmp_script,
            r##"
local Shell = require("workbench/shell")
local UI = require("ui")

ide.wb_open_tab({ path = "/repo/src/main.rs", title = "main.rs", kind = "code", dirty = true })
ide.wb_open_tab({ path = "/repo/README.md", title = "README.md", kind = "markdown" })
ide.wb_split_editor("horizontal")
ide.wb_toggle_tool_window("terminal")
ide.wb_set_badge("vcs", "3")
ide.wb_set_status_widget({ id = "cursor", text = "Ln 12, Col 4", align_right = true, priority = 10 })
ide.wb_set_status_widget({ id = "enc", text = "UTF-8", align_right = true, priority = 20 })
ide.wb_set_task({ id = "index", title = "Indexing workspace...", progress = 0.65 })
ide.wb_notify("info", "Build succeeded", "ide-metal-ui compiled in 0.8s")

local wb_state = {}
function render(ctx)
    Shell.render(ctx, wb_state, { branch = "main", connected = true }, {
        render_tool_window = function(id, rect)
            UI.empty_state(rect.x, rect.y, rect.w, rect.h, "Panel: " .. id, nil)
        end,
        render_editor = function(rect, tab)
            UI.draw_text(rect.x + 12, rect.y + 12, "Editing " .. tab.title, 13, UI.palette().fg, { font = "mono" })
        end,
    }, { x = 0, y = 0, clicked = false, down = false, up = false })
end
"##,
        )
        .unwrap();

        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let res = (|| {
            let mut ui = LuaUi::new(tmp_script.clone(), lua_dir.clone(), rt.handle().clone(), None, Arc::new(|| {}))?;
            let dl = ui.render(1280.0, 820.0);
            assert!(ui.last_error.is_none(), "Phase 3 workbench render error: {:?}", ui.last_error);
            assert!(dl.commands.len() > 50, "expected rich workbench draw list, got {}", dl.commands.len());

            // Also verify aux_window.luau renders cleanly for "settings" and "clone".
            let aux_path = lua_dir.join("workbench/aux_window.luau");
            for kind in ["settings", "clone", "diff"] {
                let mut aux = LuaUi::new_for_window(
                    aux_path.clone(),
                    lua_dir.clone(),
                    rt.handle().clone(),
                    None,
                    Arc::new(|| {}),
                    Some(kind.to_owned()),
                    None,
                )?;
                let aux_dl = aux.render(900.0, 640.0);
                assert!(aux.last_error.is_none(), "aux window '{kind}' error: {:?}", aux.last_error);
                assert!(!aux_dl.commands.is_empty());
            }
            Ok::<(), mlua::Error>(())
        })();

        let _ = std::fs::remove_file(&tmp_script);
        res.unwrap();
    }

    #[test]
    fn phase4_code_editor_view_renders_rope_syntax_diagnostics_and_lsp_overlays() {
        let lua_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("lua");
        let tmp_script = lua_dir.join("_phase4_test_harness.luau");
        std::fs::write(
            &tmp_script,
            r##"
local EditorView = require("editor/view")

local sample = [[
fn main() {
    let message = "hello metal";
    // sample comment
    println!("{}", message);
}
]]
local info = ide.ed_open("buf1", "src/main.rs", sample)
assert(info.language == "rust")
assert(info.line_count >= 5)

ide.ed_set_cursor("buf1", 1, 8, false)
ide.ed_toggle_breakpoint("buf1", 1)
ide.ed_set_diagnostics("buf1", {
    { line = 3, start_col = 4, end_col = 11, severity = "warning", message = "sample warning" },
})

local view_state = {
    scroll_y = 0,
    find_open = true,
    find_input = { value = "message", focused = true },
    signature_help = "fn println!(fmt: &str, ...)",
    hover = { x = 180, y = 90, markdown = "# println!\nPrints to stdout." },
    completions = {
        items = { { id = "1", label = "message", secondary = "&str" } },
        state = { scroll_y = 0, selected_index = 1 },
    },
}

function render(ctx)
    ide.clear(0.95, 0.95, 0.96, 1)
    EditorView.render({ x = 0, y = 0, w = ctx.width, h = ctx.height }, "buf1", view_state, { x = 100, y = 40, clicked = false })
end
"##,
        )
        .unwrap();

        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let res = (|| {
            let mut ui = LuaUi::new(tmp_script.clone(), lua_dir.clone(), rt.handle().clone(), None, Arc::new(|| {}))?;
            let dl = ui.render(1000.0, 680.0);
            assert!(ui.last_error.is_none(), "Phase 4 editor render error: {:?}", ui.last_error);
            assert!(
                dl.commands.iter().any(|c| matches!(c, DrawCmd::Squiggle { .. })),
                "expected diagnostic squiggle in draw list"
            );
            assert!(dl.commands.len() > 40, "expected rich editor draw list, got {}", dl.commands.len());
            Ok::<(), mlua::Error>(())
        })();

        let _ = std::fs::remove_file(&tmp_script);
        res.unwrap();
    }

    #[test]
    fn phase5_and_6_feature_panels_render_headlessly() {
        let init_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("lua/init.luau");
        let project_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let mut ui = LuaUi::new(init_path, project_root, rt.handle().clone(), None, Arc::new(|| {})).unwrap();

        for action_id in [
            "toolwindow.agents.toggle",
            "toolwindow.github.toggle",
            "toolwindow.database.toggle",
            "toolwindow.http.toggle",
            "toolwindow.services.toggle",
            "toolwindow.problems.toggle",
            "toolwindow.run.toggle",
            "welcome.toggle",
            "project.trustPrompt",
        ] {
            ui.on_event(&UiEvent::MenuAction { id: action_id.to_owned() });
            let dl = ui.render(1280.0, 820.0);
            assert!(ui.last_error.is_none(), "error after action '{action_id}': {:?}", ui.last_error);
            assert!(dl.commands.len() > 20, "expected rich draw list for '{action_id}'");
        }
    }
}
