use crate::models::LoaderType;
use chrono::Utc;
use serde_json::{Value, json};
use std::io::{self, Read, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;
use uuid::Uuid;

/// Default Discord Application ID (fallback when the user hasn't configured a custom one in Settings).
pub const DEFAULT_DISCORD_CLIENT_ID: &str = "1587425285844770959";

const ICON_BASE_URL: &str =
    "https://raw.githubusercontent.com/ShirokamiRyzen/Oxide-Launcher/main/assets/icons";

const MAX_FRAME_LEN: usize = 1024 * 1024;
const RETRY_INTERVAL: Duration = Duration::from_secs(5);

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RpcStatus {
    Disabled = 0,
    MissingClientId = 1,
    Connecting = 2,
    Connected = 3,
}

impl RpcStatus {
    pub fn from_u8(val: u8) -> Self {
        match val {
            0 => Self::Disabled,
            1 => Self::MissingClientId,
            2 => Self::Connecting,
            3 => Self::Connected,
            _ => Self::Disabled,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Disabled => "Disabled",
            Self::MissingClientId => "Set App ID",
            Self::Connecting => "Waiting for Discord",
            Self::Connected => "Connected",
        }
    }
}

#[derive(Debug, Clone)]
pub struct PlayingInfo {
    pub instance_name: String,
    pub mc_version: String,
    pub loader: LoaderType,
    pub loader_version: Option<String>,
    pub started_at: i64,
}

#[derive(Debug, Clone)]
enum PresenceState {
    Idle { started_at: i64 },
    Playing(PlayingInfo),
}

enum RpcCommand {
    SetEnabled(bool),
    SetClientId(String),
    SetPresence(PresenceState),
    Shutdown,
}

#[derive(Clone)]
pub struct DiscordRpcHandle {
    tx: mpsc::Sender<RpcCommand>,
    status: Arc<AtomicU8>,
}

impl DiscordRpcHandle {
    pub fn set_enabled(&self, enabled: bool) {
        let _ = self.tx.send(RpcCommand::SetEnabled(enabled));
    }

    pub fn set_client_id(&self, client_id: String) {
        let _ = self.tx.send(RpcCommand::SetClientId(client_id));
    }

    pub fn set_idle(&self) {
        let _ = self.tx.send(RpcCommand::SetPresence(PresenceState::Idle {
            started_at: Utc::now().timestamp(),
        }));
    }

    pub fn set_playing(&self, info: PlayingInfo) {
        let _ = self.tx.send(RpcCommand::SetPresence(PresenceState::Playing(info)));
    }

    pub fn shutdown(&self) {
        let _ = self.tx.send(RpcCommand::Shutdown);
    }

    pub fn status(&self) -> RpcStatus {
        RpcStatus::from_u8(self.status.load(Ordering::Relaxed))
    }
}

pub struct DiscordRpcManager {
    handle: DiscordRpcHandle,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl DiscordRpcManager {
    pub fn new(enabled: bool, client_id: String) -> Self {
        let (tx, rx) = mpsc::channel();
        let initial_status = if !enabled {
            RpcStatus::Disabled
        } else if resolve_client_id(&client_id).is_empty() {
            RpcStatus::MissingClientId
        } else {
            RpcStatus::Connecting
        };
        let status = Arc::new(AtomicU8::new(initial_status as u8));
        let status_clone = Arc::clone(&status);

        let thread = std::thread::Builder::new()
            .name("discord-rpc".into())
            .spawn(move || rpc_worker_loop(rx, status_clone, enabled, client_id))
            .ok();

        Self {
            handle: DiscordRpcHandle { tx, status },
            thread,
        }
    }

    pub fn handle(&self) -> DiscordRpcHandle {
        self.handle.clone()
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.handle.set_enabled(enabled);
    }

    pub fn set_client_id(&self, client_id: String) {
        self.handle.set_client_id(client_id);
    }

    pub fn status(&self) -> RpcStatus {
        self.handle.status()
    }

    pub fn shutdown(&mut self) {
        self.handle.shutdown();
        // Drop the JoinHandle without blocking the UI thread if a pipe read is in flight.
        let _ = self.thread.take();
    }
}

impl Drop for DiscordRpcManager {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn resolve_client_id(custom_id: &str) -> &str {
    let trimmed = custom_id.trim();
    if !trimmed.is_empty() {
        trimmed
    } else {
        DEFAULT_DISCORD_CLIENT_ID.trim()
    }
}

fn set_status(status: &Arc<AtomicU8>, new_status: RpcStatus) {
    status.store(new_status as u8, Ordering::Relaxed);
}

fn rpc_worker_loop(
    rx: mpsc::Receiver<RpcCommand>,
    status: Arc<AtomicU8>,
    mut enabled: bool,
    mut client_id: String,
) {
    let mut presence = PresenceState::Idle {
        started_at: Utc::now().timestamp(),
    };
    let mut stream: Option<IpcStream> = None;
    let mut dirty = true;

    loop {
        let effective_id = resolve_client_id(&client_id).to_string();

        if !enabled {
            if let Some(mut s) = stream.take() {
                clear_and_close(&mut s);
            }
            set_status(&status, RpcStatus::Disabled);
            dirty = true;
        } else if effective_id.is_empty() {
            if let Some(mut s) = stream.take() {
                clear_and_close(&mut s);
            }
            set_status(&status, RpcStatus::MissingClientId);
            dirty = true;
        } else {
            if stream.is_none() {
                set_status(&status, RpcStatus::Connecting);
                match connect_and_handshake(&effective_id) {
                    Ok(s) => {
                        stream = Some(s);
                        set_status(&status, RpcStatus::Connected);
                        dirty = true;
                    }
                    Err(_) => {
                        set_status(&status, RpcStatus::Connecting);
                    }
                }
            }

            if dirty && let Some(s) = stream.as_mut() {
                if send_set_activity(s, &presence).is_ok() {
                    dirty = false;
                } else {
                    stream = None;
                    set_status(&status, RpcStatus::Connecting);
                }
            }
        }

        match rx.recv_timeout(RETRY_INTERVAL) {
            Ok(cmd) => {
                if !apply_command(
                    cmd,
                    &mut enabled,
                    &mut client_id,
                    &mut presence,
                    &mut stream,
                    &mut dirty,
                ) {
                    break;
                }
                while let Ok(next_cmd) = rx.try_recv() {
                    if !apply_command(
                        next_cmd,
                        &mut enabled,
                        &mut client_id,
                        &mut presence,
                        &mut stream,
                        &mut dirty,
                    ) {
                        if let Some(mut s) = stream.take() {
                            clear_and_close(&mut s);
                        }
                        return;
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                if let Some(mut s) = stream.take() {
                    clear_and_close(&mut s);
                }
                break;
            }
        }
    }

    if let Some(mut s) = stream.take() {
        clear_and_close(&mut s);
    }
}

fn apply_command(
    cmd: RpcCommand,
    enabled: &mut bool,
    client_id: &mut String,
    presence: &mut PresenceState,
    stream: &mut Option<IpcStream>,
    dirty: &mut bool,
) -> bool {
    match cmd {
        RpcCommand::SetEnabled(v) => {
            if *enabled != v {
                *enabled = v;
                *dirty = true;
            }
            true
        }
        RpcCommand::SetClientId(id) => {
            if *client_id != id {
                *client_id = id;
                if let Some(mut s) = stream.take() {
                    clear_and_close(&mut s);
                }
                *dirty = true;
            }
            true
        }
        RpcCommand::SetPresence(p) => {
            *presence = p;
            *dirty = true;
            true
        }
        RpcCommand::Shutdown => false,
    }
}

#[cfg(target_os = "windows")]
struct IpcStream(std::fs::File);

#[cfg(unix)]
struct IpcStream(std::os::unix::net::UnixStream);

impl Read for IpcStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.read(buf)
    }
}

impl Write for IpcStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

#[cfg(target_os = "windows")]
fn open_ipc_stream() -> io::Result<IpcStream> {
    let mut last_err = io::Error::new(io::ErrorKind::NotFound, "Discord IPC pipe not found");
    for i in 0..10 {
        let path = format!(r"\\.\pipe\discord-ipc-{i}");
        match std::fs::OpenOptions::new().read(true).write(true).open(&path) {
            Ok(file) => return Ok(IpcStream(file)),
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

#[cfg(unix)]
fn open_ipc_stream() -> io::Result<IpcStream> {
    use std::os::unix::net::UnixStream;
    use std::path::PathBuf;

    let mut base_dirs: Vec<PathBuf> = Vec::new();
    for var in ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"] {
        if let Some(val) = std::env::var_os(var)
            && !val.is_empty()
        {
            base_dirs.push(PathBuf::from(val));
        }
    }
    base_dirs.push(PathBuf::from("/tmp"));

    let subpaths = ["", "app/com.discordapp.Discord", "snap.discord"];
    let mut last_err = io::Error::new(io::ErrorKind::NotFound, "Discord IPC socket not found");

    for base in &base_dirs {
        for sub in subpaths {
            let dir = if sub.is_empty() {
                base.clone()
            } else {
                base.join(sub)
            };
            for i in 0..10 {
                let sock_path = dir.join(format!("discord-ipc-{i}"));
                match UnixStream::connect(&sock_path) {
                    Ok(stream) => {
                        let timeout = Some(Duration::from_secs(2));
                        let _ = stream.set_read_timeout(timeout);
                        let _ = stream.set_write_timeout(timeout);
                        return Ok(IpcStream(stream));
                    }
                    Err(e) => last_err = e,
                }
            }
        }
    }
    Err(last_err)
}

#[cfg(not(any(target_os = "windows", unix)))]
fn open_ipc_stream() -> io::Result<IpcStream> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Discord IPC is not supported on this platform",
    ))
}

fn write_frame<W: Write>(w: &mut W, opcode: u32, payload: &str) -> io::Result<()> {
    let bytes = payload.as_bytes();
    let len = u32::try_from(bytes.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Discord IPC frame too large"))?;
    let mut packet = Vec::with_capacity(8 + bytes.len());
    packet.extend_from_slice(&opcode.to_le_bytes());
    packet.extend_from_slice(&len.to_le_bytes());
    packet.extend_from_slice(bytes);
    w.write_all(&packet)?;
    w.flush()
}

fn read_frame<R: Read>(r: &mut R) -> io::Result<(u32, String)> {
    let mut header = [0u8; 8];
    r.read_exact(&mut header)?;
    let opcode = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
    let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
    if len > MAX_FRAME_LEN {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Discord IPC frame exceeds limit ({len} bytes)"),
        ));
    }
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf)?;
    let payload = String::from_utf8(buf)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    Ok((opcode, payload))
}

fn connect_and_handshake(client_id: &str) -> io::Result<IpcStream> {
    let mut stream = open_ipc_stream()?;
    let handshake = json!({
        "v": 1,
        "client_id": client_id,
    });
    write_frame(&mut stream, 0, &handshake.to_string())?;
    let (opcode, _resp) = read_frame(&mut stream)?;
    if opcode == 2 {
        return Err(io::Error::new(
            io::ErrorKind::ConnectionRefused,
            "Discord closed IPC during handshake",
        ));
    }
    Ok(stream)
}

fn send_set_activity(stream: &mut IpcStream, presence: &PresenceState) -> io::Result<()> {
    let activity = build_activity_json(presence);
    let payload = json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": std::process::id(),
            "activity": activity,
        },
        "nonce": Uuid::new_v4().to_string(),
    });
    write_frame(stream, 1, &payload.to_string())?;
    let (opcode, _resp) = read_frame(stream)?;
    if opcode == 2 {
        return Err(io::Error::new(
            io::ErrorKind::ConnectionReset,
            "Discord closed IPC connection",
        ));
    }
    Ok(())
}

fn clear_and_close(stream: &mut IpcStream) {
    let clear_payload = json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": std::process::id(),
        },
        "nonce": Uuid::new_v4().to_string(),
    });
    if write_frame(stream, 1, &clear_payload.to_string()).is_ok() {
        let _ = read_frame(stream);
    }
    let _ = write_frame(stream, 2, "{}");
}

fn truncate_discord_field(s: &str, max_chars: usize) -> String {
    let limit = max_chars.max(2);
    let count = s.chars().count();
    if count <= limit {
        if count < 2 {
            return format!("{s} ");
        }
        return s.to_string();
    }
    let mut out: String = s.chars().take(limit.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn loader_icon_url(loader: LoaderType) -> String {
    let filename = match loader {
        LoaderType::Vanilla => "vanilla.png",
        LoaderType::Fabric => "fabric.png",
        LoaderType::Quilt => "quilt.png",
        LoaderType::Forge => "forge.png",
        LoaderType::NeoForge => "neoforge.png",
    };
    format!("{ICON_BASE_URL}/{filename}")
}

fn build_activity_json(presence: &PresenceState) -> Value {
    let large_image = format!("{ICON_BASE_URL}/oxide.png");
    let large_text = format!("Oxide Launcher v{}", env!("CARGO_PKG_VERSION"));

    match presence {
        PresenceState::Idle { started_at } => json!({
            "type": 0,
            "details": "In Launcher",
            "state": "Ready to play",
            "timestamps": {
                "start": started_at,
            },
            "assets": {
                "large_image": large_image,
                "large_text": large_text,
            }
        }),
        PresenceState::Playing(info) => {
            let loader_label = match info.loader {
                LoaderType::Vanilla => "Vanilla".to_string(),
                _ => match info.loader_version.as_deref().map(str::trim) {
                    Some(lv) if !lv.is_empty() => format!("{} {}", info.loader.display_name(), lv),
                    _ => info.loader.display_name().to_string(),
                },
            };
            let details =
                truncate_discord_field(&format!("Minecraft {} • {}", info.mc_version, loader_label), 128);
            let state =
                truncate_discord_field(&format!("Instance: {}", info.instance_name), 128);
            let small_image = loader_icon_url(info.loader);
            let small_text = truncate_discord_field(&loader_label, 128);

            json!({
                "type": 0,
                "details": details,
                "state": state,
                "timestamps": {
                    "start": info.started_at,
                },
                "assets": {
                    "large_image": large_image,
                    "large_text": large_text,
                    "small_image": small_image,
                    "small_text": small_text,
                }
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn test_frame_roundtrip() {
        let mut buf = Cursor::new(Vec::new());
        let payload = r#"{"cmd":"SET_ACTIVITY","v":1}"#;
        write_frame(&mut buf, 1, payload).unwrap();

        buf.set_position(0);
        let (opcode, decoded) = read_frame(&mut buf).unwrap();
        assert_eq!(opcode, 1);
        assert_eq!(decoded, payload);
    }

    #[test]
    fn test_activity_json_idle() {
        let activity = build_activity_json(&PresenceState::Idle { started_at: 1700000000 });
        assert_eq!(activity["type"], 0);
        assert_eq!(activity["details"], "In Launcher");
        assert_eq!(activity["state"], "Ready to play");
        assert_eq!(activity["timestamps"]["start"], 1700000000);
        assert!(
            activity["assets"]["large_image"]
                .as_str()
                .unwrap()
                .ends_with("/oxide.png")
        );
        assert!(
            activity["assets"]["large_text"]
                .as_str()
                .unwrap()
                .starts_with("Oxide Launcher v")
        );
        assert!(activity["assets"]["small_image"].is_null());
    }

    #[test]
    fn test_activity_json_playing_fabric() {
        let activity = build_activity_json(&PresenceState::Playing(PlayingInfo {
            instance_name: "Survival SMP".into(),
            mc_version: "1.21.4".into(),
            loader: LoaderType::Fabric,
            loader_version: Some("0.16.10".into()),
            started_at: 1700001234,
        }));
        assert_eq!(activity["type"], 0);
        assert_eq!(activity["details"], "Minecraft 1.21.4 • Fabric 0.16.10");
        assert_eq!(activity["state"], "Instance: Survival SMP");
        assert_eq!(activity["timestamps"]["start"], 1700001234);
        assert!(
            activity["assets"]["large_image"]
                .as_str()
                .unwrap()
                .ends_with("/oxide.png")
        );
        assert!(
            activity["assets"]["small_image"]
                .as_str()
                .unwrap()
                .ends_with("/fabric.png")
        );
        assert_eq!(activity["assets"]["small_text"], "Fabric 0.16.10");
    }

    #[test]
    fn test_activity_json_playing_vanilla() {
        let activity = build_activity_json(&PresenceState::Playing(PlayingInfo {
            instance_name: "Pure 1.21.4".into(),
            mc_version: "1.21.4".into(),
            loader: LoaderType::Vanilla,
            loader_version: None,
            started_at: 1700005678,
        }));
        assert_eq!(activity["details"], "Minecraft 1.21.4 • Vanilla");
        assert_eq!(activity["state"], "Instance: Pure 1.21.4");
        assert_eq!(activity["timestamps"]["start"], 1700005678);
        assert!(
            activity["assets"]["small_image"]
                .as_str()
                .unwrap()
                .ends_with("/vanilla.png")
        );
        assert_eq!(activity["assets"]["small_text"], "Vanilla");
    }
}
