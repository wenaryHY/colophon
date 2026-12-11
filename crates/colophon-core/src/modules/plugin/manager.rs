use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

#[cfg(feature = "axum")]
use axum::Router;
use minijinja::Environment;
use tokio::sync::RwLock;

use super::status;
use crate::shared::error::{AppError, AppResult};
use crate::state::AppState;

use super::action_registry::ActionRegistry;
use super::asset::PluginAsset;
use super::hook::Hook;
use super::hook_registry::HookRegistry;
use super::loader::DiscoveredPlugin;
use super::manifest::PluginManifest;
use super::sandbox::{WasmHookHandler, WasmRuntime};

/// `PluginManager` — 基于 Extism Wasm 运行时的插件管理器。
///
/// Manifest 在 `init_all` 时编译并常驻缓存，每次 Hook 触发时创建短生命周期的
/// `extism::Plugin` 实例，调用完毕立即丢弃（RAII）。
pub struct PluginManager {
    hook_registry: Arc<HookRegistry>,
    manifests: Vec<PluginManifest>,
    lifecycle: tokio::sync::Mutex<()>,
    /// `plugin_id` -> 插件目录路径，用于 `init_all` 时定位 plugin.wasm
    plugin_dirs: HashMap<String, PathBuf>,
}

impl PluginManager {
    /// 创建空的 `PluginManager`（无插件）
    #[must_use]
    pub fn load() -> Self {
        Self {
            hook_registry: Arc::new(HookRegistry::new()),
            manifests: vec![],
            lifecycle: tokio::sync::Mutex::new(()),
            plugin_dirs: HashMap::new(),
        }
    }

    /// 从发现的插件列表创建 `PluginManager`，暂不编译 Wasm
    #[must_use]
    pub fn load_with(discovered: Vec<DiscoveredPlugin>) -> Self {
        let manifests: Vec<PluginManifest> =
            discovered.iter().map(|d| d.manifest.clone()).collect();
        let plugin_dirs: HashMap<String, PathBuf> = discovered
            .into_iter()
            .map(|d| (d.manifest.plugin.id.clone(), d.dir_path))
            .collect();
        Self {
            hook_registry: Arc::new(HookRegistry::new()),
            manifests,
            lifecycle: tokio::sync::Mutex::new(()),
            plugin_dirs,
        }
    }

    async fn prepare_hooks(&self, manifest: &PluginManifest) -> AppResult<Vec<Hook>> {
        let id = &manifest.plugin.id;
        let definitions = manifest
            .hooks
            .as_ref()
            .and_then(|h| h.listen.as_deref())
            .unwrap_or_default();
        if definitions.is_empty() {
            return Ok(Vec::new());
        }
        let path = self.plugin_dirs[id].join("plugin.wasm");
        if !tokio::fs::try_exists(&path).await? {
            return Err(AppError::BadRequest(format!(
                "Missing plugin.wasm for {id}"
            )));
        }
        let mut runtime = WasmRuntime::new();
        runtime
            .load_module(id, &path)
            .map_err(|e| AppError::Internal(e.to_string()))?;
        let handler = Arc::new(WasmHookHandler {
            plugin_id: id.clone(),
            wasm_runtime: Arc::new(RwLock::new(runtime)),
        });
        let mut hooks = Vec::new();
        for def in definitions {
            hooks.push(match def.hook_type.as_str() {
                "filter" => Hook::new_filter(&def.event, 0, id, handler.clone()),
                "action" => Hook::new_action(&def.event, 0, id, handler.clone()),
                other => return Err(AppError::BadRequest(format!("Unknown hook type: {other}"))),
            });
        }
        Ok(hooks)
    }

    pub async fn init_all(&self, state: &Arc<AppState>) -> AppResult<()> {
        let _guard = self.lifecycle.lock().await;
        let enabled = status::get_enabled_ids(&state.pool).await?;
        for manifest in &self.manifests {
            let id = &manifest.plugin.id;
            if !enabled.contains(id) {
                self.hook_registry.unregister_all(id).await;
                continue;
            }
            match self.prepare_hooks(manifest).await {
                Ok(hooks) => self.hook_registry.register(id, hooks).await,
                Err(error) => {
                    tracing::error!(plugin = %id, %error, "failed to initialize plugin");
                    status::set_enabled(&state.pool, id, false).await?;
                    self.hook_registry.unregister_all(id).await;
                }
            }
        }
        Ok(())
    }

    pub async fn toggle(&self, pool: &sqlx::SqlitePool, id: &str) -> AppResult<bool> {
        let _guard = self.lifecycle.lock().await;
        let manifest = self
            .manifests
            .iter()
            .find(|m| m.plugin.id == id)
            .ok_or_else(|| AppError::NotFound(format!("Unknown plugin: {id}")))?;
        let enable = !status::get_enabled_ids(pool)
            .await?
            .iter()
            .any(|name| name == id);
        let hooks = if enable {
            self.prepare_hooks(manifest).await?
        } else {
            Vec::new()
        };
        status::set_enabled(pool, id, enable).await?;
        self.hook_registry.register(id, hooks).await;
        Ok(enable)
    }

    #[must_use]
    pub fn hook_registry(&self) -> &Arc<HookRegistry> {
        &self.hook_registry
    }

    #[must_use]
    pub fn action_registry(&self) -> &Arc<ActionRegistry> {
        &self.hook_registry.action_registry
    }

    #[must_use]
    pub fn discovered_manifests(&self) -> Vec<PluginManifest> {
        self.manifests.clone()
    }

    /// No-op：Wasm 实例在 Plugin drop 时自动释放，无需显式关闭
    pub fn shutdown_all(&self) -> AppResult<()> {
        Ok(())
    }

    #[cfg(feature = "axum")]
    pub fn collect_routes(&self, _state: &Arc<AppState>) -> Router<Arc<AppState>> {
        Router::new()
    }

    pub fn extend_template_env(&self, _env: &mut Environment<'_>) -> AppResult<()> {
        Ok(())
    }

    /// 返回所有已发现的插件 ID，包括已禁用的插件。
    #[must_use]
    pub fn plugin_names(&self) -> Vec<String> {
        self.manifests.iter().map(|m| m.plugin.id.clone()).collect()
    }

    /// 检查是否没有发现插件。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.manifests.is_empty()
    }

    #[must_use]
    pub fn collect_assets(&self) -> Vec<PluginAsset> {
        vec![]
    }

    #[must_use]
    pub fn render_asset_html(&self, _placement: &str) -> String {
        String::new()
    }
}
