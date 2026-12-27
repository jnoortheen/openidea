use ide_jsonrpc::{Handler, Peer, RpcError, codes};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use thiserror::Error;

pub const EXPECTED_PROTOCOL: u32 = 5;

#[derive(Debug, Error)]
pub enum ClientError {
    #[error("failed to spawn openidea-server at {path}: {source}")]
    Spawn { path: PathBuf, source: std::io::Error },
    #[error("json-rpc error: {0}")]
    Rpc(#[from] RpcError),
    #[error("protocol mismatch: expected {expected}, server reported {actual}")]
    ProtocolMismatch { expected: u32, actual: u32 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerInfo {
    pub version: String,
    pub protocol: u32,
    pub os: String,
    pub arch: String,
    pub home: String,
    #[serde(default)]
    pub build: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct IncomingNotification {
    pub method: String,
    pub params: Value,
}

type WakeCallback = Arc<dyn Fn() + Send + Sync>;

struct ClientHandler {
    events: Arc<Mutex<VecDeque<IncomingNotification>>>,
    on_wake: Mutex<Option<WakeCallback>>,
}

impl Handler for ClientHandler {
    fn on_notification(&self, method: &str, params: Value) {
        {
            let mut q = self.events.lock();
            if q.len() >= 1024 {
                q.pop_front();
            }
            q.push_back(IncomingNotification { method: method.to_owned(), params });
        }
        if let Some(cb) = self.on_wake.lock().as_ref() {
            cb();
        }
    }

    fn on_request(&self, method: &str, _params: Value) -> Result<Value, (i64, String)> {
        if method == "plugin_secret" {
            return Ok(Value::Null);
        }
        Err((codes::METHOD_NOT_FOUND, format!("unhandled server request: {method}")))
    }
}

pub struct ServerClient {
    peer: Peer,
    info: ServerInfo,
    commands: Vec<String>,
    window_id: String,
    events: Arc<Mutex<VecDeque<IncomingNotification>>>,
    handler: Arc<ClientHandler>,
}

impl ServerClient {
    /// Spawns `openidea-server --stdio` (or `--attach <project>` if `attach` is true)
    /// and completes the `initialize` + `commands` handshake.
    pub async fn connect(server_bin: &Path, project_dir: &Path, attach: bool) -> Result<Self, ClientError> {
        let events = Arc::new(Mutex::new(VecDeque::new()));
        let handler = Arc::new(ClientHandler { events: events.clone(), on_wake: Mutex::new(None) });

        let args = if attach {
            vec!["--attach".to_owned(), project_dir.display().to_string()]
        } else {
            vec!["--stdio".to_owned()]
        };

        let peer = Peer::spawn(
            &server_bin.display().to_string(),
            &args,
            project_dir,
            &[],
            handler.clone(),
            Box::new(|line| {
                tracing::debug!(target: "openidea_server", "{line}");
            }),
        )
        .map_err(|source| ClientError::Spawn { path: server_bin.to_path_buf(), source })?;

        Self::handshake(peer, events, handler).await
    }

    /// Connects to a remote `openidea-server` over `ssh -T <host> ...` so the MacBook
    /// runs only the lightweight Metal + Luau frontend while indexing/LSP stay remote.
    pub async fn connect_ssh(
        ssh_host: &str,
        remote_bin: &str,
        project_dir: &Path,
        attach: bool,
    ) -> Result<Self, ClientError> {
        let events = Arc::new(Mutex::new(VecDeque::new()));
        let handler = Arc::new(ClientHandler { events: events.clone(), on_wake: Mutex::new(None) });

        let remote_cmd = if attach {
            format!("{remote_bin} --attach {}", project_dir.display())
        } else {
            format!("{remote_bin} --stdio")
        };

        let args = vec!["-T".to_owned(), "-o".to_owned(), "BatchMode=yes".to_owned(), ssh_host.to_owned(), remote_cmd];
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let peer = Peer::spawn(
            "ssh",
            &args,
            &cwd,
            &[],
            handler.clone(),
            Box::new(|line| {
                tracing::debug!(target: "openidea_server_ssh", "{line}");
            }),
        )
        .map_err(|source| ClientError::Spawn { path: PathBuf::from("ssh"), source })?;

        Self::handshake(peer, events, handler).await
    }

    async fn handshake(
        peer: Peer,
        events: Arc<Mutex<VecDeque<IncomingNotification>>>,
        handler: Arc<ClientHandler>,
    ) -> Result<Self, ClientError> {
        let info: ServerInfo = peer
            .request(
                "initialize",
                json!({
                    "version": env!("CARGO_PKG_VERSION"),
                    "client": "openidea-metal",
                }),
                None,
            )
            .await?;

        if info.protocol != EXPECTED_PROTOCOL {
            return Err(ClientError::ProtocolMismatch { expected: EXPECTED_PROTOCOL, actual: info.protocol });
        }

        let commands: Vec<String> = peer.request("commands", Value::Null, None).await?;
        tracing::info!(
            version = %info.version,
            protocol = info.protocol,
            commands = commands.len(),
            "connected to openidea-server"
        );

        Ok(Self { peer, info, commands, window_id: "main".to_owned(), events, handler })
    }

    pub fn set_wake_callback(&self, cb: WakeCallback) {
        *self.handler.on_wake.lock() = Some(cb);
    }

    pub fn info(&self) -> &ServerInfo {
        &self.info
    }

    pub fn commands(&self) -> &[String] {
        &self.commands
    }

    pub async fn invoke(&self, cmd: &str, args: Value) -> Result<Value, RpcError> {
        self.peer
            .request(
                "invoke",
                json!({
                    "window": self.window_id,
                    "cmd": cmd,
                    "args": args,
                }),
                None,
            )
            .await
    }

    pub fn drain_events(&self) -> Vec<IncomingNotification> {
        self.events.lock().drain(..).collect()
    }
}

/// Resolves the `openidea-server` binary path from explicit CLI arg, bundled sidecar, env var, or Cargo target dirs.
pub fn discover_server_binary(explicit: Option<&Path>) -> Option<PathBuf> {
    if let Some(path) = explicit {
        return path.exists().then(|| path.to_path_buf());
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let sidecar = dir.join("openidea-server");
        if sidecar.exists() {
            return Some(sidecar);
        }
    }
    if let Ok(env_path) = std::env::var("OPENIDEA_SERVER_BINARY") {
        let p = PathBuf::from(env_path);
        if p.exists() {
            return Some(p);
        }
    }
    let candidates = [PathBuf::from("target/release/openidea-server"), PathBuf::from("target/debug/openidea-server")];
    candidates.into_iter().find(|p| p.exists())
}
