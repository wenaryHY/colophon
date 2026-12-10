use semver::VersionReq;
use std::collections::HashSet;
use std::path::PathBuf;

use crate::shared::error::{AppError, AppResult};

use super::manifest::PluginManifest;
use super::status;

pub struct DiscoveredPlugin {
    pub manifest: PluginManifest,
    pub dir_path: PathBuf,
}

pub struct PluginLoader {
    plugin_dir: PathBuf,
    host_version: String,
}

impl PluginLoader {
    #[must_use]
    pub fn new(plugin_dir: PathBuf, host_version: &str) -> Self {
        Self {
            plugin_dir,
            host_version: host_version.to_string(),
        }
    }

    pub async fn scan_manifests(&self) -> AppResult<Vec<PluginManifest>> {
        let mut manifests = Vec::new();
        let mut dir = match tokio::fs::read_dir(&self.plugin_dir).await {
            Ok(d) => d,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                tracing::info!(
                    module = "plugin",
                    dir = %self.plugin_dir.display(),
                    "plugin directory not found, creating"
                );
                tokio::fs::create_dir_all(&self.plugin_dir).await?;
                return Ok(manifests);
            }
            Err(e) => {
                return Err(AppError::Io(e));
            }
        };

        while let Some(entry) = dir.next_entry().await? {
            let Ok(file_type) = entry.file_type().await else {
                continue;
            };

            if !file_type.is_dir() {
                continue;
            }

            let dir_name = entry.file_name().to_string_lossy().to_string();
            let manifest_path = entry.path().join("plugin.toml");

            if !tokio::fs::try_exists(&manifest_path).await.unwrap_or(false) {
                tracing::warn!(
                    module = "plugin",
                    dir = %dir_name,
                    "missing plugin.toml, skipping"
                );
                continue;
            }

            let manifest = match PluginManifest::from_file_async(&manifest_path).await {
                Ok(m) => m,
                Err(e) => {
                    tracing::error!(
                        module = "plugin",
                        dir = %dir_name,
                        error = %e,
                        "failed to parse plugin.toml"
                    );
                    continue;
                }
            };

            if manifest.plugin.id != dir_name {
                tracing::error!(
                    module = "plugin",
                    expected = %dir_name,
                    found = %manifest.plugin.id,
                    "plugin id mismatch with directory name"
                );
                continue;
            }

            manifests.push(manifest);
        }

        Ok(manifests)
    }

    pub fn check_version(&self, manifest: &PluginManifest) -> Result<bool, semver::Error> {
        let req_str = manifest
            .engine
            .as_ref()
            .and_then(|e| e.colophon.as_deref())
            .unwrap_or("*");

        let req = VersionReq::parse(req_str)?;
        let host_ver = semver::Version::parse(&self.host_version)?;
        Ok(req.matches(&host_ver))
    }

    pub async fn discover<E>(&self, executor: E) -> AppResult<Vec<DiscoveredPlugin>>
    where
        for<'e> E: sqlx::Executor<'e, Database = sqlx::Sqlite> + Copy,
    {
        let manifests = self.scan_manifests().await?;
        let enabled_ids = status::get_enabled_ids(executor).await?;
        let enabled_set: HashSet<String> = enabled_ids.into_iter().collect();

        let mut discovered = Vec::new();

        for manifest in manifests {
            match self.check_version(&manifest) {
                Ok(false) => {
                    tracing::warn!(
                        module = "plugin",
                        id = %manifest.plugin.id,
                        version = %manifest.plugin.version,
                        "plugin requires newer host version, skipping"
                    );
                    continue;
                }
                Err(e) => {
                    tracing::error!(
                        module = "plugin",
                        id = %manifest.plugin.id,
                        error = %e,
                        "version check failed"
                    );
                    continue;
                }
                Ok(true) => {}
            }

            if !enabled_set.is_empty() && !enabled_set.contains(&manifest.plugin.id) {
                tracing::info!(
                    module = "plugin",
                    id = %manifest.plugin.id,
                    "plugin not enabled, skipping"
                );
                continue;
            }

            status::ensure_installed(
                executor,
                &manifest.plugin.id,
                &manifest.plugin.title,
                &manifest.plugin.version,
            )
            .await?;

            let dir_path = self.plugin_dir.join(&manifest.plugin.id);
            discovered.push(DiscoveredPlugin { manifest, dir_path });
        }

        Ok(discovered)
    }
}
