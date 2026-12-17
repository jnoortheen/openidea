mod draw;
mod lua_ui;
#[cfg(target_os = "macos")]
mod macos;
mod rpc;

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
}

fn parse_args() -> Args {
    let mut server = None;
    let mut ssh = None;
    let mut remote_bin = "openidea-server".to_owned();
    let mut project = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut ui_script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("lua/init.luau");
    let mut attach = false;
    let mut headless = false;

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
            _ => {}
        }
    }

    Args { server, ssh, remote_bin, project, ui_script, attach, headless }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let args = parse_args();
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
