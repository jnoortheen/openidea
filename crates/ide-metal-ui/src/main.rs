mod bindings_gen;
mod draw;
mod editor;
mod lua_ui;
#[cfg(target_os = "macos")]
mod macos;
mod platform;
mod rpc;
mod workbench;

use crate::lua_ui::LuaUi;
use crate::rpc::{ServerClient, discover_server_binary};
use std::path::PathBuf;
use std::sync::Arc;

struct Args {
    server: Option<PathBuf>,
    ssh: Option<String>,
    remote_bin: String,
    project: PathBuf,
    ui_script: PathBuf,
    attach: bool,
    headless: bool,
    gen_bindings: Option<PathBuf>,
    screenshot: Option<PathBuf>,
    theme: Option<String>,
    width: f32,
    height: f32,
    scale: f32,
}

fn parse_args() -> Args {
    let mut server = None;
    let mut ssh = None;
    let mut remote_bin = "openidea-server".to_owned();
    let mut project = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut ui_script = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|d| d.join("../Resources/lua/init.luau")))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("lua/init.luau"));
    let mut attach = false;
    let mut headless = false;
    let mut gen_bindings = None;
    let mut screenshot = None;
    let mut theme = None;
    let mut width = 1240.0f32;
    let mut height = 800.0f32;
    let mut scale = 2.0f32;

    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--server" => {
                if let Some(v) = it.next() {
                    server = Some(PathBuf::from(v));
                }
            }
            "--ssh" => {
                if let Some(v) = it.next() {
                    ssh = Some(v);
                }
            }
            "--remote-bin" => {
                if let Some(v) = it.next() {
                    remote_bin = v;
                }
            }
            "--project" => {
                if let Some(v) = it.next() {
                    project = PathBuf::from(v);
                }
            }
            "--ui" => {
                if let Some(v) = it.next() {
                    ui_script = PathBuf::from(v);
                }
            }
            "--attach" => attach = true,
            "--headless" => headless = true,
            "--screenshot" => {
                if let Some(v) = it.next() {
                    screenshot = Some(PathBuf::from(v));
                }
            }
            "--theme" => {
                if let Some(v) = it.next() {
                    theme = Some(v);
                }
            }
            "--width" => {
                if let Some(v) = it.next()
                    && let Ok(n) = v.parse::<f32>()
                {
                    width = n.max(320.0);
                }
            }
            "--height" => {
                if let Some(v) = it.next()
                    && let Ok(n) = v.parse::<f32>()
                {
                    height = n.max(200.0);
                }
            }
            "--scale" => {
                if let Some(v) = it.next()
                    && let Ok(n) = v.parse::<f32>()
                {
                    scale = n.clamp(1.0, 3.0);
                }
            }
            "--gen-bindings" => {
                let out = it
                    .next()
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("lua/platform/ide_api.d.luau"));
                gen_bindings = Some(out);
            }
            _ => {}
        }
    }

    project = std::fs::canonicalize(&project).unwrap_or(project);

    Args {
        server,
        ssh,
        remote_bin,
        project,
        ui_script,
        attach,
        headless,
        gen_bindings,
        screenshot,
        theme,
        width,
        height,
        scale,
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let args = parse_args();
    if let Some(out_path) = &args.gen_bindings {
        let ts_path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../src/bindings.ts");
        let content = bindings_gen::generate_luau_definitions(&ts_path)?;
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(out_path, content)?;
        println!("Generated Luau bindings at {}", out_path.display());
        return Ok(());
    }
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;

    let server: Option<Arc<ServerClient>> = if let Some(host) = &args.ssh {
        match rt.block_on(ServerClient::connect_ssh(host, &args.remote_bin, &args.project, args.attach)) {
            Ok(client) => Some(Arc::new(client)),
            Err(e) => {
                tracing::warn!("could not connect via ssh to {host} ({e}); starting standalone");
                None
            }
        }
    } else if let Some(bin) = discover_server_binary(args.server.as_deref()) {
        match rt.block_on(ServerClient::connect(&bin, &args.project, args.attach)) {
            Ok(client) => Some(Arc::new(client)),
            Err(e) => {
                tracing::warn!("could not connect to openidea-server ({e}); starting standalone");
                None
            }
        }
    } else {
        tracing::info!(
            "openidea-server binary not found (build with `cargo build -p ide-host --bin openidea-server`); starting standalone"
        );
        None
    };

    if let Some(out_path) = &args.screenshot {
        let mut ui = LuaUi::new(args.ui_script, args.project, rt.handle().clone(), server, Arc::new(|| {}))?;
        if let Some(theme) = &args.theme {
            ui.set_theme(theme);
        }
        let dl = ui.render(args.width, args.height);
        #[cfg(target_os = "macos")]
        {
            macos::render_screenshot(&dl, args.width, args.height, args.scale, out_path)
                .map_err(|e| format!("screenshot failed: {e}"))?;
            println!("Saved Metal screenshot ({} cmds) to {}", dl.commands.len(), out_path.display());
            return Ok(());
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (dl, out_path);
            return Err("--screenshot requires macOS Metal".into());
        }
    }

    if args.headless {
        let mut ui = LuaUi::new(args.ui_script, args.project, rt.handle().clone(), server, Arc::new(|| {}))?;
        let dl = ui.render(1180.0, 760.0);
        println!("Headless render succeeded: {} draw commands", dl.commands.len());
        return Ok(());
    }

    #[cfg(target_os = "macos")]
    {
        macos::run_app(args.ui_script, args.project, rt.handle().clone(), server)?;
        Ok(())
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = (args, rt, server);
        Err("GUI mode is macOS-only; pass --headless on other platforms".into())
    }
}
