
pub mod discord_rpc;

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum PlatformError {
    #[error("failed to resolve platform directory: {0}")]
    PathResolution(String),
    #[error("platform operation not supported on {0:?}: {1}")]
    Unsupported(PlatformId, String),
    #[error("system command failed: {0}")]
    SystemCommand(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlatformId {
    Windows,
    Linux,
    Android,
    MacOs,
    SteamDeck,
    ChromeOs,
    Ios,
}

impl PlatformId {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::Linux => "Linux",
            Self::Android => "Android",
            Self::MacOs => "macOS",
            Self::SteamDeck => "Steam Deck (SteamOS)",
            Self::ChromeOs => "ChromeOS",
            Self::Ios => "iOS",
        }
    }

    pub fn is_mobile(self) -> bool {
        matches!(self, Self::Android | Self::Ios)
    }

    pub fn is_handheld(self) -> bool {
        matches!(self, Self::SteamDeck)
    }

    pub fn is_desktop(self) -> bool {
        matches!(self, Self::Windows | Self::Linux | Self::MacOs | Self::ChromeOs)
    }

    pub fn current() -> Self {
        #[cfg(target_os = "windows")]
        {
            Self::Windows
        }
        #[cfg(target_os = "android")]
        {
            Self::Android
        }
        #[cfg(target_os = "macos")]
        {
            Self::MacOs
        }
        #[cfg(target_os = "ios")]
        {
            Self::Ios
        }
        #[cfg(target_os = "linux")]
        {
            if is_steam_deck() {
                Self::SteamDeck
            } else if is_chromeos_crostini() {
                Self::ChromeOs
            } else {
                Self::Linux
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn is_steam_deck() -> bool {
    if std::env::var_os("SteamDeck").is_some() {
        return true;
    }
    if let Ok(board) = std::fs::read_to_string("/sys/class/dmi/id/product_name") {
        let b = board.trim();
        if b.eq_ignore_ascii_case("Jupiter") || b.eq_ignore_ascii_case("Galileo") {
            return true;
        }
    }
    false
}

#[cfg(target_os = "linux")]
fn is_chromeos_crostini() -> bool {
    std::path::Path::new("/dev/.cros_milestone").exists()
        || std::env::var_os("SOMMELIER_VERSION").is_some()
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CpuArch {
    X64,
    Arm64,
    X86,
    Arm32,
    Other(String),
}

impl CpuArch {
    pub fn current() -> Self {
        match std::env::consts::ARCH {
            "x86_64" => Self::X64,
            "aarch64" => Self::Arm64,
            "x86" => Self::X86,
            "arm" => Self::Arm32,
            other => Self::Other(other.to_string()),
        }
    }

    pub fn as_mojang_arch(&self) -> &'static str {
        match self {
            Self::X64 => "x64",
            Self::Arm64 => "arm64",
            Self::X86 => "x86",
            Self::Arm32 => "arm32",
            Self::Other(_) => "unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EditionSupport {
    Native,
    CompatibilityEngine,
    OfficialAppIntegration,
    LinuxEnvironment,
    Experimental,
    Unsupported,
}

impl EditionSupport {
    pub fn is_available(self) -> bool {
        !matches!(self, Self::Unsupported)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Native => "Compatible Runtime",
            Self::CompatibilityEngine => "Mobile Compatibility Engine",
            Self::OfficialAppIntegration => "Official App Integration",
            Self::LinuxEnvironment => "Linux Environment",
            Self::Experimental => "Experimental (Restricted)",
            Self::Unsupported => "Unsupported",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PlatformCapabilityRow {
    pub platform: PlatformId,
    pub architectures: &'static [&'static str],
    pub java_edition: EditionSupport,
    pub bedrock_edition: EditionSupport,
    pub credential_backend: &'static str,
    pub primary_release_tier: &'static str,
}

pub fn compatibility_matrix() -> Vec<PlatformCapabilityRow> {
    vec![
        PlatformCapabilityRow {
            platform: PlatformId::Windows,
            architectures: &["x64", "ARM64"],
            java_edition: EditionSupport::Native,
            bedrock_edition: EditionSupport::OfficialAppIntegration,
            credential_backend: "Windows Credential Manager",
            primary_release_tier: "Tier 1 (First Stable Release)",
        },
        PlatformCapabilityRow {
            platform: PlatformId::Linux,
            architectures: &["x64", "ARM64"],
            java_edition: EditionSupport::Native,
            bedrock_edition: EditionSupport::Unsupported,
            credential_backend: "Linux Secret Service (libsecret)",
            primary_release_tier: "Tier 1 (First Stable Release)",
        },
        PlatformCapabilityRow {
            platform: PlatformId::Android,
            architectures: &["ARM64", "x64"],
            java_edition: EditionSupport::CompatibilityEngine,
            bedrock_edition: EditionSupport::OfficialAppIntegration,
            credential_backend: "Android Keystore",
            primary_release_tier: "Tier 1 (First Stable Release)",
        },
        PlatformCapabilityRow {
            platform: PlatformId::MacOs,
            architectures: &["Intel x64", "Apple Silicon ARM64"],
            java_edition: EditionSupport::Native,
            bedrock_edition: EditionSupport::Unsupported,
            credential_backend: "macOS Keychain",
            primary_release_tier: "Tier 2",
        },
        PlatformCapabilityRow {
            platform: PlatformId::SteamDeck,
            architectures: &["x64"],
            java_edition: EditionSupport::Native,
            bedrock_edition: EditionSupport::Unsupported,
            credential_backend: "Linux Secret Service (KWallet/libsecret)",
            primary_release_tier: "Tier 1 (Linux Integration)",
        },
        PlatformCapabilityRow {
            platform: PlatformId::ChromeOs,
            architectures: &["x64", "ARM64"],
            java_edition: EditionSupport::LinuxEnvironment,
            bedrock_edition: EditionSupport::OfficialAppIntegration,
            credential_backend: "Linux Secret Service / Android Keystore",
            primary_release_tier: "Tier 2",
        },
        PlatformCapabilityRow {
            platform: PlatformId::Ios,
            architectures: &["ARM64"],
            java_edition: EditionSupport::Experimental,
            bedrock_edition: EditionSupport::OfficialAppIntegration,
            credential_backend: "iOS Keychain",
            primary_release_tier: "Experimental",
        },
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformPaths {
    pub data_dir: PathBuf,
    pub config_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub instances_dir: PathBuf,
    pub assets_dir: PathBuf,
    pub libraries_dir: PathBuf,
    pub runtimes_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub is_portable: bool,
}

impl PlatformPaths {
    pub fn resolve(portable_root: Option<&Path>) -> Result<Self, PlatformError> {
        if let Some(root) = portable_root {
            return Ok(Self::from_root(root.to_path_buf(), true));
        }

        if let Some(root) = std::env::var_os("AVE_DATA_DIR") {
            let p = PathBuf::from(root);
            if !p.as_os_str().is_empty() {
                return Ok(Self::from_root(p, false));
            }
        }

        if let Ok(exe) = std::env::current_exe() {
            if let Some(parent) = exe.parent() {
                if parent.join(".portable").exists() || parent.join("ave-portable.flag").exists() {
                    return Ok(Self::from_root(parent.join("ave-data"), true));
                }
            }
        }

        #[cfg(target_os = "android")]
        {
            let base = dirs::data_local_dir()
                .unwrap_or_else(|| PathBuf::from("/data/user/0/io.avelauncher/files"));
            return Ok(Self::from_root(base.join("AVE-Launcher"), false));
        }

        let data_dir = dirs::data_local_dir()
            .ok_or_else(|| PlatformError::PathResolution("no local data dir available".into()))?
            .join("AVE-Launcher");
        let config_dir = dirs::config_dir()
            .ok_or_else(|| PlatformError::PathResolution("no config dir available".into()))?
            .join("AVE-Launcher");
        let cache_dir = dirs::cache_dir()
            .ok_or_else(|| PlatformError::PathResolution("no cache dir available".into()))?
            .join("AVE-Launcher");

        Ok(Self {
            instances_dir: data_dir.join("instances"),
            assets_dir: data_dir.join("assets"),
            libraries_dir: data_dir.join("libraries"),
            runtimes_dir: data_dir.join("runtimes"),
            logs_dir: data_dir.join("logs"),
            data_dir,
            config_dir,
            cache_dir,
            is_portable: false,
        })
    }

    pub fn from_root(root: PathBuf, is_portable: bool) -> Self {
        Self {
            instances_dir: root.join("instances"),
            assets_dir: root.join("assets"),
            libraries_dir: root.join("libraries"),
            runtimes_dir: root.join("runtimes"),
            logs_dir: root.join("logs"),
            config_dir: root.join("config"),
            cache_dir: root.join("cache"),
            data_dir: root,
            is_portable,
        }
    }

    pub fn ensure_dirs(&self) -> Result<(), PlatformError> {
        for dir in [
            &self.data_dir,
            &self.config_dir,
            &self.cache_dir,
            &self.instances_dir,
            &self.assets_dir,
            &self.libraries_dir,
            &self.runtimes_dir,
            &self.logs_dir,
        ] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemSpecs {
    pub platform: PlatformId,
    pub arch: CpuArch,
    pub os_version: String,
    pub cpu_cores: usize,
    pub total_ram_mb: u64,
    pub available_ram_mb: u64,
    pub display_server: Option<String>,
    pub gamemode_available: bool,
}

impl SystemSpecs {
    pub fn detect() -> Self {
        let platform = PlatformId::current();
        let arch = CpuArch::current();
        let cpu_cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        let (total_ram_mb, available_ram_mb) = detect_memory_mb();
        let display_server = detect_display_server();
        let gamemode_available = detect_gamemode();

        Self {
            platform,
            arch,
            os_version: std::env::consts::OS.to_string(),
            cpu_cores,
            total_ram_mb,
            available_ram_mb,
            display_server,
            gamemode_available,
        }
    }
}

pub fn detect_memory_mb() -> (u64, u64) {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        if let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") {
            let mut total_kb = 0u64;
            let mut avail_kb = 0u64;
            let mut free_kb = 0u64;
            let mut buffers_kb = 0u64;
            let mut cached_kb = 0u64;
            for line in meminfo.lines() {
                let parse_kb = |rest: &str| {
                    rest.split_whitespace()
                        .next()
                        .and_then(|v| v.parse::<u64>().ok())
                        .unwrap_or(0)
                };
                if let Some(rest) = line.strip_prefix("MemTotal:") {
                    total_kb = parse_kb(rest);
                } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
                    avail_kb = parse_kb(rest);
                } else if let Some(rest) = line.strip_prefix("MemFree:") {
                    free_kb = parse_kb(rest);
                } else if let Some(rest) = line.strip_prefix("Buffers:") {
                    buffers_kb = parse_kb(rest);
                } else if let Some(rest) = line.strip_prefix("Cached:") {
                    cached_kb = parse_kb(rest);
                }
            }
            if total_kb > 0 {
                let avail = if avail_kb > 0 {
                    avail_kb
                } else if free_kb + buffers_kb + cached_kb > 0 {
                    free_kb + buffers_kb + cached_kb
                } else {
                    total_kb / 2
                };
                return (total_kb / 1024, avail / 1024);
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        #[repr(C)]
        struct MemoryStatusEx {
            dw_length: u32,
            dw_memory_load: u32,
            ull_total_phys: u64,
            ull_avail_phys: u64,
            ull_total_page_file: u64,
            ull_avail_page_file: u64,
            ull_total_virtual: u64,
            ull_avail_virtual: u64,
            ull_avail_extended_virtual: u64,
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GlobalMemoryStatusEx(lpBuffer: *mut MemoryStatusEx) -> i32;
        }
        let mut status = MemoryStatusEx {
            dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
            dw_memory_load: 0,
            ull_total_phys: 0,
            ull_avail_phys: 0,
            ull_total_page_file: 0,
            ull_avail_page_file: 0,
            ull_total_virtual: 0,
            ull_avail_virtual: 0,
            ull_avail_extended_virtual: 0,
        };
        if unsafe { GlobalMemoryStatusEx(&mut status) } != 0 && status.ull_total_phys > 0 {
            return (
                status.ull_total_phys / (1024 * 1024),
                status.ull_avail_phys / (1024 * 1024),
            );
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(out) = std::process::Command::new("sysctl").args(["-n", "hw.memsize"]).output() {
            if let Ok(bytes) = String::from_utf8_lossy(&out.stdout).trim().parse::<u64>() {
                if bytes > 0 {
                    let total_mb = bytes / (1024 * 1024);
                    return (total_mb, total_mb / 2);
                }
            }
        }
    }
    (8192, 4096)
}

fn detect_display_server() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            return Some("Wayland".to_string());
        }
        if std::env::var_os("DISPLAY").is_some() {
            return Some("X11".to_string());
        }
        return None;
    }
    #[cfg(target_os = "windows")]
    {
        Some("Win32/DWM".to_string())
    }
    #[cfg(target_os = "macos")]
    {
        Some("Cocoa/Quartz".to_string())
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        Some("SurfaceFlinger/Mobile".to_string())
    }
}

fn detect_gamemode() -> bool {
    #[cfg(target_os = "linux")]
    {
        if let Ok(path) = std::env::var("PATH") {
            for dir in std::env::split_paths(&path) {
                if dir.join("gamemoderun").exists() {
                    return true;
                }
            }
        }
    }
    false
}

pub trait PlatformServices: Send + Sync {
    fn open_browser(&self, url: &str) -> Result<(), PlatformError>;
    fn open_folder(&self, path: &Path) -> Result<(), PlatformError>;
    fn create_desktop_shortcut(&self, name: &str, exec_path: &Path) -> Result<(), PlatformError>;
}

#[derive(Debug, Default, Clone)]
pub struct NativePlatformServices;

impl PlatformServices for NativePlatformServices {
    fn open_browser(&self, url: &str) -> Result<(), PlatformError> {
        if !(url.starts_with("https://") || url.starts_with("http://")) {
            return Err(PlatformError::SystemCommand(
                "refusing to open non-http(s) URL in system browser".into(),
            ));
        }

        #[cfg(target_os = "linux")]
        {
            std::process::Command::new("xdg-open")
                .arg(url)
                .spawn()
                .map_err(|e| PlatformError::SystemCommand(e.to_string()))?;
            return Ok(());
        }
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            let mut cmd = std::process::Command::new("rundll32");
            cmd.args(["url.dll,FileProtocolHandler", url]);
            cmd.creation_flags(0x08000000);
            cmd.spawn()
                .map_err(|e| PlatformError::SystemCommand(e.to_string()))?;
            return Ok(());
        }
        #[cfg(target_os = "macos")]
        {
            std::process::Command::new("open")
                .arg(url)
                .spawn()
                .map_err(|e| PlatformError::SystemCommand(e.to_string()))?;
            return Ok(());
        }
        #[allow(unreachable_code)]
        Err(PlatformError::Unsupported(
            PlatformId::current(),
            "open_browser must be bridged via mobile lifecycle".into(),
        ))
    }

    fn open_folder(&self, path: &Path) -> Result<(), PlatformError> {
        #[cfg(target_os = "linux")]
        {
            std::process::Command::new("xdg-open")
                .arg(path)
                .spawn()
                .map_err(|e| PlatformError::SystemCommand(e.to_string()))?;
            return Ok(());
        }
        #[cfg(target_os = "windows")]
        {
            let _ = std::fs::create_dir_all(path);
            let raw = path.to_string_lossy();
            let clean = raw
                .strip_prefix(r"\\?\UNC\")
                .map(|s| format!(r"\\{s}"))
                .or_else(|| raw.strip_prefix(r"\\?\").map(|s| s.to_string()))
                .unwrap_or_else(|| raw.to_string());
            if clean.is_empty() || clean == r"\\" {
                return Err(PlatformError::SystemCommand("Invalid folder path".into()));
            }
            std::process::Command::new("explorer")
                .arg(clean)
                .spawn()
                .map_err(|e| PlatformError::SystemCommand(e.to_string()))?;
            return Ok(());
        }
        #[cfg(target_os = "macos")]
        {
            std::process::Command::new("open")
                .arg(path)
                .spawn()
                .map_err(|e| PlatformError::SystemCommand(e.to_string()))?;
            return Ok(());
        }
        #[allow(unreachable_code)]
        Err(PlatformError::Unsupported(
            PlatformId::current(),
            "open_folder is not supported on this platform".into(),
        ))
    }

    fn create_desktop_shortcut(&self, name: &str, exec_path: &Path) -> Result<(), PlatformError> {
        #[cfg(target_os = "linux")]
        {
            let data_dir = dirs::data_local_dir()
                .ok_or_else(|| PlatformError::PathResolution("no local data dir".into()))?;
            let apps_dir = data_dir.join("applications");
            std::fs::create_dir_all(&apps_dir)?;
            let safe_name = name.replace(['/', '\\', ' '], "_").to_lowercase();
            let icon_path = data_dir
                .join("icons")
                .join("hicolor")
                .join("256x256")
                .join("apps")
                .join("ave-launcher.png");
            let icon_line = if icon_path.exists() {
                icon_path.display().to_string()
            } else {
                "ave-launcher".to_string()
            };
            let content = format!(
                "[Desktop Entry]\nType=Application\nName={name}\nExec=\"{}\"\nIcon={icon_line}\nCategories=Game;\nTerminal=false\nStartupWMClass=ave-launcher\n",
                exec_path.display()
            );
            std::fs::write(apps_dir.join(format!("{safe_name}.desktop")), &content)?;
            if let Some(desk_dir) = dirs::desktop_dir() {
                let _ = std::fs::create_dir_all(&desk_dir);
                let desk_file = desk_dir.join(format!("{safe_name}.desktop"));
                if std::fs::write(&desk_file, &content).is_ok() {
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        let _ = std::fs::set_permissions(&desk_file, std::fs::Permissions::from_mode(0o755));
                    }
                }
            }
            return Ok(());
        }
        #[cfg(target_os = "windows")]
        {
            let exec_str = exec_path.to_string_lossy().replace('\'', "''");
            let work_str = exec_path
                .parent()
                .map(|p| p.to_string_lossy().replace('\'', "''"))
                .unwrap_or_default();
            if let Ok(profile) = std::env::var("USERPROFILE") {
                let desk_lnk = PathBuf::from(&profile).join("Desktop").join(format!("{name}.lnk"));
                let ps = format!(
                    "$ws = New-Object -ComObject WScript.Shell; $s = $ws.CreateShortcut('{}'); $s.TargetPath = '{}'; $s.WorkingDirectory = '{}'; $s.IconLocation = '{},0'; $s.Save()",
                    desk_lnk.to_string_lossy().replace('\'', "''"),
                    exec_str,
                    work_str,
                    exec_str
                );
                let _ = std::process::Command::new("powershell")
                    .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
                    .status();
            }
            return Ok(());
        }
        #[allow(unreachable_code)]
        {
            let _ = (name, exec_path);
            Err(PlatformError::Unsupported(
                PlatformId::current(),
                "desktop shortcut creation is unsupported on this OS".into(),
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compatibility_matrix_is_honest() {
        let matrix = compatibility_matrix();
        let linux = matrix.iter().find(|r| r.platform == PlatformId::Linux).unwrap();
        assert_eq!(linux.java_edition, EditionSupport::Native);
        assert_eq!(linux.bedrock_edition, EditionSupport::Unsupported);

        let android = matrix.iter().find(|r| r.platform == PlatformId::Android).unwrap();
        assert_eq!(android.java_edition, EditionSupport::CompatibilityEngine);
        assert_eq!(android.bedrock_edition, EditionSupport::OfficialAppIntegration);

        let ios = matrix.iter().find(|r| r.platform == PlatformId::Ios).unwrap();
        assert_eq!(ios.java_edition, EditionSupport::Experimental);
    }

    #[test]
    fn portable_paths_resolve_cleanly() {
        let tmp = std::env::temp_dir().join("ave-platform-test");
        let paths = PlatformPaths::resolve(Some(&tmp)).unwrap();
        assert!(paths.is_portable);
        assert_eq!(paths.instances_dir, tmp.join("instances"));
    }

    #[test]
    fn system_specs_detects_cores_and_ram() {
        let specs = SystemSpecs::detect();
        assert!(specs.cpu_cores >= 1);
        assert!(specs.total_ram_mb > 0);
    }
}
