
use ave_platform::PlatformId;
use ave_versions::ModLoaderKind;
use serde::{Deserialize, Serialize};
use thiserror::Error;

const MODRINTH_API_V2: &str = "https://api.modrinth.com/v2";

#[derive(Debug, Error)]
pub enum ModError {
    #[error("HTTP error querying mod repository: {0}")]
    Http(#[from] reqwest::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContentCategory {
    Mod,
    Modpack,
    ResourcePack,
    ShaderPack,
}

impl ContentCategory {
    pub fn modrinth_project_type(self) -> &'static str {
        match self {
            Self::Mod => "mod",
            Self::Modpack => "modpack",
            Self::ResourcePack => "resourcepack",
            Self::ShaderPack => "shader",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModSearchHit {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub author: String,
    pub downloads: u64,
    pub categories: Vec<String>,
    pub icon_url: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct ModrinthSearchResponse {
    hits: Vec<ModSearchHit>,
}

pub struct ModRepositoryClient {
    http: reqwest::Client,
}

impl ModRepositoryClient {
    pub fn new() -> Result<Self, ModError> {
        let http = reqwest::Client::builder()
            .user_agent("AVE-Launcher/1.0.0 (contact@ave-launcher.io)")
            .build()?;
        Ok(Self { http })
    }

    pub async fn search(
        &self,
        query: &str,
        category: ContentCategory,
        mc_version: Option<&str>,
        loader: Option<ModLoaderKind>,
        limit: u32,
        offset: u32,
    ) -> Result<Vec<ModSearchHit>, ModError> {
        let mut facets = vec![format!(
            "[\"project_type:{}\"]",
            category.modrinth_project_type()
        )];
        if let Some(v) = mc_version {
            facets.push(format!("[\"versions:{v}\"]"));
        }
        if let Some(l) = loader {
            if l != ModLoaderKind::Vanilla {
                facets.push(format!("[\"categories:{}\"]", l.slug()));
            }
        }
        let facets_param = format!("[{}]", facets.join(","));

        let resp = self
            .http
            .get(format!("{MODRINTH_API_V2}/search"))
            .query(&[
                ("query", query),
                ("facets", &facets_param),
                ("limit", &limit.to_string()),
                ("offset", &offset.to_string()),
            ])
            .send()
            .await?
            .error_for_status()?
            .json::<ModrinthSearchResponse>()
            .await?;

        Ok(resp.hits)
    }

    pub async fn resolve_latest_file_with_deps(
        &self,
        project_id: &str,
        mc_version: Option<&str>,
        loader: Option<ModLoaderKind>,
    ) -> Result<Vec<(String, String, Option<String>)>, ModError> {
        #[derive(Deserialize)]
        struct ModFileHashes {
            sha1: Option<String>,
        }
        #[derive(Deserialize)]
        struct ModFile {
            url: String,
            filename: String,
            primary: bool,
            hashes: Option<ModFileHashes>,
        }
        #[derive(Deserialize)]
        struct ModDep {
            project_id: Option<String>,
            dependency_type: String,
        }
        #[derive(Deserialize)]
        struct ModVersion {
            game_versions: Vec<String>,
            loaders: Vec<String>,
            files: Vec<ModFile>,
            #[serde(default)]
            dependencies: Vec<ModDep>,
        }

        let mut results = Vec::new();
        let mut visited = std::collections::HashSet::new();
        let mut queue = std::collections::VecDeque::new();
        queue.push_back((project_id.to_string(), 0u8));

        while let Some((pid, depth)) = queue.pop_front() {
            if !visited.insert(pid.clone()) {
                continue;
            }
            let mut req = self
                .http
                .get(format!("{MODRINTH_API_V2}/project/{pid}/version"));
            let mut q: Vec<(&str, String)> = Vec::new();
            if let Some(mv) = mc_version {
                q.push(("game_versions", format!("[\"{mv}\"]")));
            }
            if let Some(l) = loader {
                if l != ModLoaderKind::Vanilla {
                    q.push(("loaders", format!("[\"{}\"]", l.slug())));
                }
            }
            if !q.is_empty() {
                req = req.query(&q);
            }
            let Ok(resp) = req.send().await else {
                continue;
            };
            let Ok(ok_resp) = resp.error_for_status() else {
                continue;
            };
            let Ok(versions) = ok_resp.json::<Vec<ModVersion>>().await else {
                continue;
            };

            for v in versions {
                let mc_ok = mc_version.map_or(true, |mv| v.game_versions.iter().any(|gv| gv == mv));
                let loader_ok = loader.map_or(true, |l| {
                    l == ModLoaderKind::Vanilla || v.loaders.iter().any(|ld| ld.eq_ignore_ascii_case(l.slug()))
                });
                if mc_ok && loader_ok {
                    if let Some(f) = v.files.iter().find(|f| f.primary).or_else(|| v.files.first()) {
                        let sha1 = f.hashes.as_ref().and_then(|h| h.sha1.clone());
                        results.push((f.url.clone(), f.filename.clone(), sha1));
                        if depth < 2 {
                            for dep in v.dependencies {
                                if dep.dependency_type == "required" {
                                    if let Some(dep_pid) = dep.project_id {
                                        queue.push_back((dep_pid, depth + 1));
                                    }
                                }
                            }
                        }
                        break;
                    }
                }
            }
        }
        Ok(results)
    }

    pub async fn resolve_latest_file(
        &self,
        project_id: &str,
        mc_version: Option<&str>,
        loader: Option<ModLoaderKind>,
    ) -> Result<Option<(String, String, Option<String>)>, ModError> {
        #[derive(Deserialize)]
        struct ModFile {
            url: String,
            filename: String,
            primary: bool,
            hashes: Option<ModFileHashes>,
        }
        #[derive(Deserialize)]
        struct ModFileHashes {
            sha1: Option<String>,
        }
        #[derive(Deserialize)]
        struct ModVersion {
            game_versions: Vec<String>,
            loaders: Vec<String>,
            files: Vec<ModFile>,
        }

        let mut req = self
            .http
            .get(format!("{MODRINTH_API_V2}/project/{project_id}/version"));
        let mut q: Vec<(&str, String)> = Vec::new();
        if let Some(mv) = mc_version {
            q.push(("game_versions", format!("[\"{mv}\"]")));
        }
        if let Some(l) = loader {
            if l != ModLoaderKind::Vanilla {
                q.push(("loaders", format!("[\"{}\"]", l.slug())));
            }
        }
        if !q.is_empty() {
            req = req.query(&q);
        }
        let versions = req
            .send()
            .await?
            .error_for_status()?
            .json::<Vec<ModVersion>>()
            .await?;

        for v in versions {
            let mc_ok = mc_version.map_or(true, |mv| v.game_versions.iter().any(|gv| gv == mv));
            let loader_ok = loader.map_or(true, |l| {
                l == ModLoaderKind::Vanilla || v.loaders.iter().any(|ld| ld.eq_ignore_ascii_case(l.slug()))
            });
            if mc_ok && loader_ok {
                if let Some(f) = v.files.iter().find(|f| f.primary).or_else(|| v.files.first()) {
                    let sha1 = f.hashes.as_ref().and_then(|h| h.sha1.clone());
                    return Ok(Some((f.url.clone(), f.filename.clone(), sha1)));
                }
            }
        }
        Ok(None)
    }
}

pub fn check_platform_compatibility(
    mod_name: &str,
    category: ContentCategory,
    dest_platform: PlatformId,
) -> Option<String> {
    if dest_platform == PlatformId::Android && category == ContentCategory::ShaderPack {
        return Some(format!(
            "Shader pack '{mod_name}' may require Zink/Turnip on Android and can severely impact mobile thermals/FPS."
        ));
    }
    let lower = mod_name.to_lowercase();
    if dest_platform == PlatformId::Android && (lower.contains("vulkanmod") || lower.contains("nvidium")) {
        return Some(format!(
            "Mod '{mod_name}' targets desktop GPU features and may not work on Android compatibility layers."
        ));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warns_on_desktop_gpu_mods_for_android() {
        let w = check_platform_compatibility("Nvidium", ContentCategory::Mod, PlatformId::Android);
        assert!(w.is_some());
        assert!(check_platform_compatibility("Sodium", ContentCategory::Mod, PlatformId::Linux).is_none());
    }
}
