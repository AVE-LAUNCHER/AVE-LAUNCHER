
use ave_platform::{CpuArch, PlatformId};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const MOJANG_MANIFEST_V2_URL: &str =
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Debug, Error)]
pub enum VersionError {
    #[error("HTTP error fetching version metadata: {0}")]
    Http(#[from] reqwest::Error),
    #[error("version not found: {0}")]
    NotFound(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VersionType {
    Release,
    Snapshot,
    OldBeta,
    OldAlpha,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModLoaderKind {
    Vanilla,
    Fabric,
    Quilt,
    Forge,
    NeoForge,
    OptiFine,
}

impl ModLoaderKind {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Vanilla => "Vanilla",
            Self::Fabric => "Fabric",
            Self::Quilt => "Quilt",
            Self::Forge => "Forge",
            Self::NeoForge => "NeoForge",
            Self::OptiFine => "OptiFine",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::Vanilla => "vanilla",
            Self::Fabric => "fabric",
            Self::Quilt => "quilt",
            Self::Forge => "forge",
            Self::NeoForge => "neoforge",
            Self::OptiFine => "optifine",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatestVersions {
    pub release: String,
    pub snapshot: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: VersionType,
    pub url: String,
    #[serde(rename = "releaseTime")]
    pub release_time: String,
    pub sha1: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionManifest {
    pub latest: LatestVersions,
    pub versions: Vec<VersionEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryRuleOs {
    pub name: Option<String>,
    pub arch: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryRule {
    pub action: String,
    pub os: Option<LibraryRuleOs>,
}

pub fn rules_allow(rules: &[LibraryRule], platform: PlatformId, arch: &CpuArch) -> bool {
    if rules.is_empty() {
        return true;
    }

    let os_name = match platform {
        PlatformId::Windows => "windows",
        PlatformId::MacOs => "osx",
        PlatformId::Linux | PlatformId::SteamDeck | PlatformId::ChromeOs | PlatformId::Android => {
            "linux"
        }
        PlatformId::Ios => "osx",
    };

    let mut allowed = false;
    for rule in rules {
        let matches_os = match &rule.os {
            None => true,
            Some(os) => {
                let name_ok = os.name.as_deref().map_or(true, |n| n == os_name);
                let arch_ok = os
                    .arch
                    .as_deref()
                    .map_or(true, |a| a == arch.as_mojang_arch());
                name_ok && arch_ok
            }
        };
        if matches_os {
            allowed = rule.action == "allow";
        }
    }
    allowed
}

pub async fn fetch_version_manifest(client: &reqwest::Client) -> Result<VersionManifest, VersionError> {
    let manifest = client
        .get(MOJANG_MANIFEST_V2_URL)
        .send()
        .await?
        .error_for_status()?
        .json::<VersionManifest>()
        .await?;
    Ok(manifest)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadArtifact {
    pub path: Option<String>,
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryDownloads {
    pub artifact: Option<DownloadArtifact>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionLibrary {
    pub name: String,
    pub downloads: Option<LibraryDownloads>,
    #[serde(default)]
    pub rules: Vec<LibraryRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionDownloads {
    pub client: DownloadArtifact,
    #[serde(default)]
    pub server: Option<DownloadArtifact>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetIndexInfo {
    pub id: String,
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JavaVersionInfo {
    pub component: String,
    #[serde(rename = "majorVersion")]
    pub major_version: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionDetails {
    pub id: String,
    #[serde(rename = "mainClass")]
    pub main_class: String,
    #[serde(rename = "assetIndex")]
    pub asset_index: AssetIndexInfo,
    pub downloads: VersionDownloads,
    pub libraries: Vec<VersionLibrary>,
    #[serde(rename = "javaVersion", default)]
    pub java_version: Option<JavaVersionInfo>,
}

pub fn required_java_major(mc_version: &str, java_version: Option<&JavaVersionInfo>) -> u32 {
    if let Some(jv) = java_version {
        if jv.major_version > 0 {
            return jv.major_version;
        }
    }
    let clean = mc_version.split(['-', ' ']).next().unwrap_or(mc_version);
    let mut parts = clean.split('.');
    let major = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(1);
    let minor = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(21);
    let patch = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    if major >= 26 {
        return 21;
    }
    if major == 1 {
        if minor >= 21 || (minor == 20 && patch >= 5) {
            return 21;
        }
        if minor >= 18 {
            return 17;
        }
        if minor == 17 {
            return 16;
        }
        return 8;
    }
    21
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetObject {
    pub hash: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetIndexMap {
    pub objects: std::collections::HashMap<String, AssetObject>,
}

pub async fn fetch_version_details(
    client: &reqwest::Client,
    version_id: &str,
) -> Result<VersionDetails, VersionError> {
    let manifest = fetch_version_manifest(client).await?;
    let entry = manifest
        .versions
        .into_iter()
        .find(|v| v.id == version_id)
        .ok_or_else(|| VersionError::NotFound(version_id.to_string()))?;

    let details = client
        .get(&entry.url)
        .send()
        .await?
        .error_for_status()?
        .json::<VersionDetails>()
        .await?;
    Ok(details)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FabricMavenLib {
    pub name: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FabricProfile {
    #[serde(rename = "mainClass")]
    pub main_class: String,
    pub libraries: Vec<FabricMavenLib>,
}

pub async fn fetch_fabric_profile(
    client: &reqwest::Client,
    mc_version: &str,
) -> Result<Option<FabricProfile>, VersionError> {
    #[derive(Deserialize)]
    struct LoaderEntry {
        loader: LoaderMeta,
    }
    #[derive(Deserialize)]
    struct LoaderMeta {
        version: String,
    }

    let loaders = client
        .get(format!("https://meta.fabricmc.net/v2/versions/loader/{mc_version}"))
        .send()
        .await?
        .json::<Vec<LoaderEntry>>()
        .await
        .unwrap_or_default();

    let Some(first) = loaders.first() else {
        return Ok(None);
    };

    let profile = client
        .get(format!(
            "https://meta.fabricmc.net/v2/versions/loader/{mc_version}/{}/profile/json",
            first.loader.version
        ))
        .send()
        .await?
        .error_for_status()?
        .json::<FabricProfile>()
        .await?;

    Ok(Some(profile))
}

pub fn maven_coord_to_path(coord: &str) -> Option<String> {
    let mut parts = coord.split(':');
    let group = parts.next()?.replace('.', "/");
    let artifact = parts.next()?;
    let version = parts.next()?;
    Some(format!("{group}/{artifact}/{version}/{artifact}-{version}.jar"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_rules_filter_by_os() {
        let rules = vec![
            LibraryRule {
                action: "allow".into(),
                os: None,
            },
            LibraryRule {
                action: "disallow".into(),
                os: Some(LibraryRuleOs {
                    name: Some("windows".into()),
                    arch: None,
                }),
            },
        ];
        assert!(rules_allow(&rules, PlatformId::Linux, &CpuArch::X64));
        assert!(!rules_allow(&rules, PlatformId::Windows, &CpuArch::X64));
    }
}
