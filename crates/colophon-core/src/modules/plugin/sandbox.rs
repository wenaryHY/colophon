use extism::{CompiledPlugin, Manifest, Plugin, PluginBuilder, Wasm};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use tokio::time::timeout;

use super::hook::{HookContext, HookData, HookHandler};
use crate::shared::error::{AppError, AppResult};

/// Wasm 沙箱错误类型
#[derive(Debug, thiserror::Error)]
pub enum PluginError {
    #[error("Wasm 编译失败: {0}")]
    WasmCompileError(String),

    #[error("Wasm 运行时错误: {0}")]
    RuntimeError(String),

    #[error("序列化/反序列化失败: {0}")]
    SerializationError(String),

    #[error("Hook 执行超时")]
    TimeoutError,
}

/// 宿主 -> Wasm 的请求
#[derive(Serialize)]
struct HookRequest {
    hook_name: String,
    data: serde_json::Value,
}

/// Wasm -> 宿主 的响应（Filter 必须返回修改后的数据，Action 返回 null）
#[derive(Deserialize)]
struct HookResponse {
    #[serde(default)]
    modified_data: Option<serde_json::Value>,
    #[serde(default)]
    error: Option<String>,
}

/// File-backed manifest descriptors for standalone sandbox probes.
pub struct WasmRuntime {
    pub manifests: HashMap<String, Manifest>,
}

impl Default for WasmRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl WasmRuntime {
    #[must_use]
    pub fn new() -> Self {
        Self {
            manifests: HashMap::new(),
        }
    }

    /// Prepare a file-backed manifest without compiling it.
    pub fn load_module(&mut self, plugin_id: &str, wasm_path: &Path) -> Result<(), PluginError> {
        // Wasm::file 是 infallible 的（仅构造描述符，编译在 Plugin 创建时发生）
        let wasm = Wasm::file(wasm_path);
        let manifest = sandbox_manifest(wasm);
        self.manifests.insert(plugin_id.to_string(), manifest);
        Ok(())
    }

    /// 检查某个插件是否已加载
    #[must_use]
    pub fn has_module(&self, plugin_id: &str) -> bool {
        self.manifests.contains_key(plugin_id)
    }
}

/// Wasm 插件 Hook 处理器 — 实现 `HookHandler` trait，桥接 Wasm 调用
pub struct WasmHookHandler {
    pub plugin_id: String,
    compiled: Arc<CompiledPlugin>,
}

fn sandbox_manifest(wasm: Wasm) -> Manifest {
    Manifest::new([wasm])
        .with_allowed_hosts(std::iter::empty())
        .with_allowed_paths(std::iter::empty())
        .with_timeout(Duration::from_secs(WASM_HOOK_TIMEOUT_SECS))
        .with_memory_max(160) // 160 × 64 KiB = 10 MiB
}

impl WasmHookHandler {
    /// Snapshot the module at activation. In-flight hooks keep the old generation alive.
    pub async fn compile(id: &str, path: &Path) -> AppResult<Self> {
        let bytes = tokio::fs::read(path).await?;
        let compiled = tokio::task::spawn_blocking(move || {
            let module = PluginBuilder::new(sandbox_manifest(Wasm::data(bytes)))
                .with_wasi(true)
                .compile()
                .map_err(|e| PluginError::WasmCompileError(e.to_string()))?;
            let probe = Plugin::new_from_compiled(&module)
                .map_err(|e| PluginError::RuntimeError(e.to_string()))?;
            if !probe.function_exists("handle_hook") {
                return Err(PluginError::WasmCompileError(
                    "missing handle_hook export".into(),
                ));
            }
            Ok(module)
        })
        .await
        .map_err(|e| AppError::Internal(format!("Wasm compilation task failed: {e}")))?
        .map_err(|e| {
            tracing::error!(plugin = id, error = %e, "Wasm activation failed");
            AppError::BadRequest(format!("Invalid Wasm plugin: {id}"))
        })?;
        Ok(Self {
            plugin_id: id.to_owned(),
            compiled: Arc::new(compiled),
        })
    }
}

/// Wasm hook 调用的最大允许执行时间。
///
/// 双重防御：
/// 1. extism Manifest 层的 `with_timeout(Duration::from_secs(5))` 在 Wasm 引擎
///    内部掐断死循环（Fuel/epoch 机制）
/// 2. tokio 层的 `timeout()` 在外部掐断 `spawn_blocking` 等待
const WASM_HOOK_TIMEOUT_SECS: u64 = 5;
/// 纵深防御：拒绝超大返回值，防止 `serde_json` 解析时 OOM（1 MB）
const MAX_WASM_OUTPUT_BYTES: usize = 1024 * 1024;

async fn invoke_wasm_blocking(
    compiled: Arc<CompiledPlugin>,
    plugin_id: &str,
    hook_name: &str,
    json_input: String,
) -> AppResult<(String, u128)> {
    let blocking_task = tokio::task::spawn_blocking(move || {
        let mut plugin = Plugin::new_from_compiled(&compiled)
            .map_err(|e| PluginError::RuntimeError(e.to_string()))?;

        let start = std::time::Instant::now();
        let result: Result<String, extism::Error> = plugin.call("handle_hook", &json_input);
        let guest_us = start.elapsed().as_micros();

        // RAII: 显式释放 Plugin，确保 Wasm 线性内存正确回收
        drop(plugin);

        let output = result.map_err(|e| PluginError::RuntimeError(e.to_string()))?;
        if output.len() > MAX_WASM_OUTPUT_BYTES {
            return Err(PluginError::SerializationError(format!(
                "Wasm 返回值过大: {} bytes (上限 {})",
                output.len(),
                MAX_WASM_OUTPUT_BYTES
            )));
        }

        Ok((output, guest_us))
    });

    match timeout(Duration::from_secs(WASM_HOOK_TIMEOUT_SECS), blocking_task).await {
        Ok(Ok(Ok(value))) => Ok(value),
        Ok(Ok(Err(e))) => {
            tracing::error!(
                module = "wasm",
                plugin = %plugin_id,
                hook = %hook_name,
                error = %e,
                "wasm execution failed"
            );
            Err(AppError::Internal(format!("Wasm 插件错误: {e}")))
        }
        Ok(Err(join_err)) => {
            tracing::error!(
                module = "wasm",
                plugin = %plugin_id,
                hook = %hook_name,
                error = %join_err,
                "wasm spawn_blocking join error"
            );
            Err(AppError::Internal(format!("Wasm 调用线程异常: {join_err}")))
        }
        Err(_elapsed) => {
            tracing::warn!(
                module = "wasm",
                plugin = %plugin_id,
                hook = %hook_name,
                timeout_secs = WASM_HOOK_TIMEOUT_SECS,
                "wasm hook timed out"
            );
            Err(AppError::Internal(format!(
                "Wasm hook '{hook_name}' 执行超时（超过 {WASM_HOOK_TIMEOUT_SECS} 秒）"
            )))
        }
    }
}

#[async_trait::async_trait]
impl HookHandler for WasmHookHandler {
    async fn run(&self, ctx: &mut HookContext) -> AppResult<()> {
        let started = std::time::Instant::now();
        // 1. 序列化 HookContext 为 JSON（扁平化去掉 Rust enum 包装）
        let inner_data = hook_data_to_value(&ctx.data)?;
        let request = HookRequest {
            hook_name: ctx.hook_name.clone(),
            data: inner_data,
        };
        let json_input = serde_json::to_string(&request)
            .map_err(|e| AppError::Internal(format!("Wasm 请求序列化失败: {e}")))?;

        // 2. 通过 spawn_blocking + timeout 调用 Wasm
        let (json_output, guest_us) = invoke_wasm_blocking(
            self.compiled.clone(),
            &self.plugin_id,
            &ctx.hook_name,
            json_input,
        )
        .await?;

        // 4. 反序列化响应
        let response: HookResponse = serde_json::from_str(&json_output).map_err(|e| {
            tracing::error!(
                module = "wasm",
                plugin = %self.plugin_id,
                error = %e,
                raw_output = %json_output,
                "wasm response deserialization failed"
            );
            AppError::Internal(format!("Wasm 返回值反序列化失败: {e}"))
        })?;

        // 5. 检查 wasm 返回的错误
        if let Some(ref err) = response.error {
            tracing::warn!(
                module = "wasm",
                plugin = %self.plugin_id,
                hook = %ctx.hook_name,
                error = %err,
                "wasm plugin returned error"
            );
            return Err(AppError::Internal(format!("Wasm 插件错误: {err}")));
        }

        // 6. 如果有 modified_data，重新包装为 HookData enum 并更新 ctx
        if let Some(modified) = response.modified_data {
            ctx.data = value_to_hook_data(&ctx.hook_name, modified)
                .map_err(|e| AppError::Internal(format!("修改后的数据反序列化失败: {e}")))?;
        }

        tracing::debug!(plugin = %self.plugin_id, hook = %ctx.hook_name,
            guest_us, total_us = started.elapsed().as_micros(), "wasm hook executed");
        Ok(())
    }
}

/// 将 `HookData` 转换为扁平的 `serde_json::Value（去掉外部` tagged enum 包装）
fn hook_data_to_value(data: &HookData) -> Result<serde_json::Value, AppError> {
    use super::hook::HookData;
    let value = match data {
        HookData::PostBeforeSave(d) => serde_json::to_value(d),
        HookData::PostAfterSave(d) => serde_json::to_value(d),
        HookData::PostAfterPublish(d) => serde_json::to_value(d),
        HookData::PostBeforeRender(d) => serde_json::to_value(d),
        HookData::CommentBeforeCreate(d) => serde_json::to_value(d),
    };
    value.map_err(|e| AppError::Internal(format!("HookData 序列化失败: {e}")))
}

/// 将扁平的 `serde_json::Value` 重新包装为 `HookData` enum
fn value_to_hook_data(hook_name: &str, value: serde_json::Value) -> Result<HookData, AppError> {
    use super::hook::HookData;
    let data = match hook_name {
        "post.before_save" => HookData::PostBeforeSave(
            serde_json::from_value(value)
                .map_err(|e| AppError::Internal(format!("PostBeforeSaveData 反序列化: {e}")))?,
        ),
        "post.after_save" => HookData::PostAfterSave(
            serde_json::from_value(value)
                .map_err(|e| AppError::Internal(format!("PostAfterSaveData 反序列化: {e}")))?,
        ),
        "post.after_publish" => HookData::PostAfterPublish(
            serde_json::from_value(value)
                .map_err(|e| AppError::Internal(format!("PostAfterPublishData 反序列化: {e}")))?,
        ),
        "post.before_render" => HookData::PostBeforeRender(
            serde_json::from_value(value)
                .map_err(|e| AppError::Internal(format!("PostBeforeRenderData 反序列化: {e}")))?,
        ),
        "comment.before_create" => {
            HookData::CommentBeforeCreate(serde_json::from_value(value).map_err(|e| {
                AppError::Internal(format!("CommentBeforeCreateData 反序列化: {e}"))
            })?)
        }
        _ => {
            return Err(AppError::Internal(format!(
                "unknown hook for re-wrap: {hook_name}"
            )));
        }
    };
    Ok(data)
}
