use crate::modules::theme::repository;
use crate::modules::theme::{ThemeConfig, ThemeManifest};
use crate::shared::error::{AppError, AppResult};
use sqlx::SqlitePool;
use std::path::{Path, PathBuf};
use tokio::fs;

pub struct ThemeService {
    themes_dir: PathBuf,
}

impl ThemeService {
    #[must_use]
    pub fn new(themes_dir: PathBuf) -> Self {
        Self { themes_dir }
    }

    /// 扫描主题目录，加载所有主题清单（若磁盘未覆盖 `default`，补充内置默认主题）
    pub async fn scan_themes(&self) -> AppResult<Vec<ThemeManifest>> {
        let mut themes = Vec::new();

        if fs::try_exists(&self.themes_dir).await? {
            let mut entries = fs::read_dir(&self.themes_dir).await?;
            while let Some(entry) = entries.next_entry().await? {
                let path = entry.path();
                let is_dir = entry.file_type().await.is_ok_and(|ft| ft.is_dir());
                if !is_dir {
                    continue;
                }
                match Self::load_manifest(&path).await {
                    Ok(manifest) => themes.push(manifest),
                    Err(e) => {
                        tracing::warn!(
                            module = "theme",
                            path = %path.display(),
                            error = %e,
                            "failed to load theme manifest, skipping"
                        );
                    }
                }
            }
        }

        if !themes.iter().any(|t| t.slug == "default")
            && let Some(content) = crate::embedded::get_default_theme_manifest_str()
        {
            match toml::from_str::<ThemeManifest>(&content) {
                Ok(manifest) => themes.push(manifest),
                Err(e) => {
                    tracing::warn!(
                        module = "theme",
                        error = %e,
                        "failed to parse embedded default theme.toml"
                    );
                }
            }
        }

        Ok(themes)
    }

    /// 从主题目录加载 `theme.toml` 清单
    async fn load_manifest(theme_dir: &Path) -> AppResult<ThemeManifest> {
        let manifest_path = theme_dir.join("theme.toml");

        let content = match fs::read_to_string(&manifest_path).await {
            Ok(c) => c,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(AppError::BadRequest(format!(
                    "theme.toml not found in {}",
                    theme_dir.display()
                )));
            }
            Err(e) => return Err(AppError::Io(e)),
        };

        let manifest: ThemeManifest = toml::from_str(&content)
            .map_err(|e| AppError::Anyhow(anyhow::anyhow!("Failed to parse theme.toml: {e}")))?;

        Ok(manifest)
    }

    /// 获取所有主题及其激活状态
    pub async fn list_themes(&self, pool: &SqlitePool) -> AppResult<(Vec<ThemeManifest>, String)> {
        let themes = self.scan_themes().await?;
        let active_theme = repository::get_active_theme(pool).await?;

        Ok((themes, active_theme))
    }

    /// 获取主题详情及其配置
    pub async fn get_theme_detail(
        &self,
        pool: &SqlitePool,
        slug: &str,
    ) -> AppResult<(ThemeManifest, ThemeConfig)> {
        let themes = self.scan_themes().await?;
        let manifest = themes
            .into_iter()
            .find(|t| t.slug == slug)
            .ok_or_else(|| AppError::NotFound(format!("主题 '{slug}' 未找到")))?;

        let config = repository::get_config(pool, slug)
            .await?
            .unwrap_or_default();

        Ok((manifest, config))
    }

    /// 保存主题配置
    pub async fn save_theme_config(
        &self,
        pool: &SqlitePool,
        slug: &str,
        config: &ThemeConfig,
    ) -> AppResult<()> {
        let themes = self.scan_themes().await?;
        if !themes.iter().any(|t| t.slug == slug) {
            return Err(AppError::NotFound(format!("主题 '{slug}' 未找到")));
        }

        repository::save_config(pool, slug, config).await?;
        Ok(())
    }

    /// 激活主题
    pub async fn activate_theme(&self, pool: &SqlitePool, slug: &str) -> AppResult<()> {
        let themes = self.scan_themes().await?;
        if !themes.iter().any(|t| t.slug == slug) {
            return Err(AppError::NotFound(format!("主题 '{slug}' 未找到")));
        }

        repository::set_active_theme(pool, slug).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::ThemeService;

    #[tokio::test]
    async fn scan_themes_falls_back_to_embedded_default_when_disk_empty() {
        let dir = tempfile::tempdir().unwrap();
        let service = ThemeService::new(dir.path().to_path_buf());
        let themes = service.scan_themes().await.unwrap();
        assert!(
            themes.iter().any(|t| t.slug == "default"),
            "embedded default theme should be available even when themes_dir is empty"
        );
    }
}
