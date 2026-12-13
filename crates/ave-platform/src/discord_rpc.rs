
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const OP_HANDSHAKE: u32 = 0;
const OP_FRAME: u32 = 1;
const OP_CLOSE: u32 = 2;

pub const DEFAULT_DISCORD_APP_ID: &str = "1580268124530286797";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscordPresenceConfig {
    pub enabled: bool,
    pub app_id: String,
    pub large_image: String,
    pub website_url: String,
}

impl Default for DiscordPresenceConfig {
    fn default() -> Self {
        let env_app_id = std::env::var("AVE_DISCORD_APP_ID")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_DISCORD_APP_ID.to_string());
        Self {
            enabled: true,
            app_id: env_app_id.trim().to_string(),
            large_image: "https://avemc.info/ave_logo.png?v=115".to_string(),
            website_url: "https://avemc.info/".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscordPresenceState {
    pub details: String,
    pub state: String,
    pub start_timestamp: i64,
    pub large_text: String,
    pub small_image: Option<String>,
    pub small_text: Option<String>,
}

impl Default for DiscordPresenceState {
    fn default() -> Self {
        Self {
            details: "In Launcher".to_string(),
            state: "AVE Engine • Ready".to_string(),
            start_timestamp: unix_now(),
            large_text: "AVE Launcher".to_string(),
            small_image: None,
            small_text: None,
        }
    }
}

pub fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn encode_ipc_frame(opcode: u32, payload: &Value) -> Vec<u8> {
    let body = payload.to_string();
    let bytes = body.as_bytes();
    let mut frame = Vec::with_capacity(8 + bytes.len());
    frame.extend_from_slice(&opcode.to_le_bytes());
    frame.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    frame.extend_from_slice(bytes);
    frame
}

pub fn build_activity_payload(
    pid: u32,
    nonce: u64,
    config: &DiscordPresenceConfig,
    presence: &DiscordPresenceState,
) -> Value {
    let large_image = if config.large_image.trim().is_empty() {
        "ave_logo"
    } else {
        config.large_image.trim()
    };

    let mut assets = json!({
        "large_image": large_image,
        "large_text": presence.large_text,
    });
    if let Some(small_img) = presence.small_image.as_deref().filter(|s| !s.trim().is_empty()) {
        assets["small_image"] = json!(small_img);
    }
    if let Some(small_txt) = presence.small_text.as_deref().filter(|s| !s.trim().is_empty()) {
        assets["small_text"] = json!(small_txt);
    }

    json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": pid,
            "activity": {
                "details": presence.details,
                "state": presence.state,
                "timestamps": {
                    "start": presence.start_timestamp
                },
                "assets": assets,
                "buttons": [
                    {
                        "label": "Visit website",
                        "url": if config.website_url.trim().is_empty() { "https://avemc.info/" } else { config.website_url.trim() }
                    }
                ]
            }
        },
        "nonce": nonce.to_string()
    })
}

#[cfg(unix)]
enum IpcTransport {
    Unix(std::os::unix::net::UnixStream),
}

#[cfg(windows)]
enum IpcTransport {
    Pipe(std::fs::File),
}

#[cfg(not(any(unix, windows)))]
enum IpcTransport {}

impl IpcTransport {
    fn connect() -> Result<Self, String> {
        #[cfg(unix)]
        {
            let mut dirs = Vec::new();
            if let Ok(xdg) = std::env::var("XDG_RUNTIME_DIR") {
                if !xdg.trim().is_empty() {
                    dirs.push(std::path::PathBuf::from(xdg));
                }
            }
            if let Ok(tmp) = std::env::var("TMPDIR") {
                if !tmp.trim().is_empty() {
                    dirs.push(std::path::PathBuf::from(tmp));
                }
            }
            if let Ok(uid) = std::fs::read_to_string("/proc/self/loginuid") {
                let uid = uid.trim();
                if !uid.is_empty() && uid != "4294967295" {
                    dirs.push(std::path::PathBuf::from(format!("/run/user/{uid}")));
                }
            }
            dirs.push(std::path::PathBuf::from("/tmp"));

            for dir in dirs {
                for idx in 0..10 {
                    let sock_path = dir.join(format!("discord-ipc-{idx}"));
                    if sock_path.exists() {
                        if let Ok(stream) = std::os::unix::net::UnixStream::connect(&sock_path) {
                            let _ = stream.set_read_timeout(Some(Duration::from_millis(1200)));
                            let _ = stream.set_write_timeout(Some(Duration::from_millis(1200)));
                            return Ok(Self::Unix(stream));
                        }
                    }
                }
            }
            Err("Discord desktop client not detected (no discord-ipc socket found)".to_string())
        }

        #[cfg(windows)]
        {
            for idx in 0..10 {
                let pipe_path = format!(r"\\.\pipe\discord-ipc-{idx}");
                if let Ok(file) = std::fs::OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open(&pipe_path)
                {
                    return Ok(Self::Pipe(file));
                }
            }
            Err("Discord desktop client not detected (no discord-ipc pipe found)".to_string())
        }

        #[cfg(not(any(unix, windows)))]
        {
            Err("Discord IPC is not supported on this platform".to_string())
        }
    }

    fn write_frame(&mut self, opcode: u32, payload: &Value) -> Result<(), String> {
        let frame = encode_ipc_frame(opcode, payload);
        match self {
            #[cfg(unix)]
            Self::Unix(s) => s.write_all(&frame).map_err(|e| format!("IPC write failed: {e}")),
            #[cfg(windows)]
            Self::Pipe(f) => f.write_all(&frame).map_err(|e| format!("IPC write failed: {e}")),
        }
    }

    fn read_frame(&mut self) -> Result<(u32, Value), String> {
        let mut header = [0u8; 8];
        match self {
            #[cfg(unix)]
            Self::Unix(s) => s
                .read_exact(&mut header)
                .map_err(|e| format!("IPC header read failed: {e}"))?,
            #[cfg(windows)]
            Self::Pipe(f) => f
                .read_exact(&mut header)
                .map_err(|e| format!("IPC header read failed: {e}"))?,
        }
        let op = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
        let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        if len > 1024 * 1024 {
            return Err("Discord IPC frame too large".to_string());
        }
        let mut body = vec![0u8; len];
        match self {
            #[cfg(unix)]
            Self::Unix(s) => s
                .read_exact(&mut body)
                .map_err(|e| format!("IPC body read failed: {e}"))?,
            #[cfg(windows)]
            Self::Pipe(f) => f
                .read_exact(&mut body)
                .map_err(|e| format!("IPC body read failed: {e}"))?,
        }
        let val: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        Ok((op, val))
    }
}

struct RpcInner {
    config: DiscordPresenceConfig,
    state: DiscordPresenceState,
    transport: Option<IpcTransport>,
    connected_app_id: Option<String>,
    nonce: u64,
    last_status: String,
}

#[derive(Clone)]
pub struct DiscordRpcManager {
    inner: Arc<Mutex<RpcInner>>,
}

impl DiscordRpcManager {
    pub fn new(config: DiscordPresenceConfig) -> Self {
        let status = if !config.enabled {
            "Discord: Rich Presence disabled".to_string()
        } else {
            "Discord: Connecting...".to_string()
        };
        Self {
            inner: Arc::new(Mutex::new(RpcInner {
                config,
                state: DiscordPresenceState::default(),
                transport: None,
                connected_app_id: None,
                nonce: 0,
                last_status: status,
            })),
        }
    }

    pub fn update_config(&self, config: DiscordPresenceConfig) -> String {
        let mut guard = self.inner.lock().unwrap();
        let app_changed = guard.config.app_id != config.app_id;
        let disabled = !config.enabled;
        guard.config = config;
        if disabled || app_changed {
            if let Some(mut tr) = guard.transport.take() {
                let _ = tr.write_frame(OP_CLOSE, &json!({}));
            }
            guard.connected_app_id = None;
        }
        drop(guard);
        self.sync_now()
    }

    pub fn set_presence(&self, presence: DiscordPresenceState) -> String {
        {
            let mut guard = self.inner.lock().unwrap();
            guard.state = presence;
        }
        self.sync_now()
    }

    pub fn status(&self) -> String {
        self.inner.lock().unwrap().last_status.clone()
    }

    pub fn sync_now(&self) -> String {
        let mut guard = self.inner.lock().unwrap();
        if !guard.config.enabled {
            if let Some(mut tr) = guard.transport.take() {
                let _ = tr.write_frame(OP_CLOSE, &json!({}));
            }
            guard.connected_app_id = None;
            guard.last_status = "Discord RPC: Disabled".to_string();
            return guard.last_status.clone();
        }

        let app_id = guard.config.app_id.trim().to_string();
        if app_id.is_empty() {
            if IpcTransport::connect().is_ok() {
                guard.last_status = "Discord: Auto-detected (ready for AVE Presence)".to_string();
            } else {
                guard.last_status = "Discord: Not running (auto-connects when Discord opens)".to_string();
            }
            return guard.last_status.clone();
        }

        if guard.transport.is_none() || guard.connected_app_id.as_deref() != Some(app_id.as_str()) {
            match IpcTransport::connect() {
                Ok(mut tr) => {
                    let handshake = json!({
                        "v": 1,
                        "client_id": app_id,
                    });
                    if let Err(e) = tr.write_frame(OP_HANDSHAKE, &handshake) {
                        guard.last_status = format!("Discord RPC: Handshake failed ({e})");
                        return guard.last_status.clone();
                    }
                    match tr.read_frame() {
                        Ok((_op, val)) => {
                            if val.get("evt").and_then(|v| v.as_str()) == Some("ERROR") {
                                let msg = val
                                    .pointer("/data/message")
                                    .and_then(|m| m.as_str())
                                    .unwrap_or("Invalid Discord Application ID");
                                guard.last_status = format!("Discord RPC Error: {msg}");
                                return guard.last_status.clone();
                            }
                        }
                        Err(e) => {
                            guard.last_status = format!("Discord RPC: No response ({e})");
                            return guard.last_status.clone();
                        }
                    }
                    guard.transport = Some(tr);
                    guard.connected_app_id = Some(app_id.clone());
                }
                Err(e) => {
                    guard.transport = None;
                    guard.connected_app_id = None;
                    guard.last_status = format!("Discord RPC: {e}");
                    return guard.last_status.clone();
                }
            }
        }

        guard.nonce += 1;
        let payload = build_activity_payload(
            std::process::id(),
            guard.nonce,
            &guard.config,
            &guard.state,
        );

        let write_res = if let Some(tr) = guard.transport.as_mut() {
            let res = tr.write_frame(OP_FRAME, &payload);
            if res.is_ok() {
                let _ = tr.read_frame();
            }
            res
        } else {
            Err("No transport".to_string())
        };

        match write_res {
            Ok(()) => {
                guard.last_status = format!(
                    "Discord RPC: Connected ({} — {})",
                    guard.state.details, guard.state.state
                );
            }
            Err(e) => {
                guard.transport = None;
                guard.connected_app_id = None;
                guard.last_status = format!("Discord RPC: Disconnected ({e})");
            }
        }

        guard.last_status.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_ipc_frame_with_little_endian_header() {
        let payload = json!({"v": 1, "client_id": "123456"});
        let frame = encode_ipc_frame(OP_HANDSHAKE, &payload);
        assert_eq!(&frame[0..4], &0u32.to_le_bytes());
        let body_len = u32::from_le_bytes([frame[4], frame[5], frame[6], frame[7]]) as usize;
        assert_eq!(frame.len(), 8 + body_len);
        let decoded: Value = serde_json::from_slice(&frame[8..]).unwrap();
        assert_eq!(decoded["client_id"], "123456");
    }

    #[test]
    fn builds_activity_payload_with_ave_logo_and_timestamps() {
        let cfg = DiscordPresenceConfig {
            enabled: true,
            app_id: "999999999999999999".to_string(),
            large_image: "ave_logo".to_string(),
            website_url: "https://avemc.info/".to_string(),
        };
        let state = DiscordPresenceState {
            details: "Playing Minecraft 1.21.11".to_string(),
            state: "In Game".to_string(),
            start_timestamp: 1_700_000_000,
            large_text: "AVE Launcher".to_string(),
            small_image: Some("ave_logo".to_string()),
            small_text: Some("AVE Engine".to_string()),
        };

        let payload = build_activity_payload(42, 7, &cfg, &state);
        assert_eq!(payload["cmd"], "SET_ACTIVITY");
        assert_eq!(payload["nonce"], "7");
        assert_eq!(payload["args"]["pid"], 42);
        assert_eq!(payload["args"]["activity"]["details"], "Playing Minecraft 1.21.11");
        assert_eq!(payload["args"]["activity"]["state"], "In Game");
        assert_eq!(payload["args"]["activity"]["timestamps"]["start"], 1_700_000_000);
        assert_eq!(payload["args"]["activity"]["assets"]["large_image"], "ave_logo");
        assert_eq!(payload["args"]["activity"]["assets"]["large_text"], "AVE Launcher");
    }
}
