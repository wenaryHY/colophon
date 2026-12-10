//! `ToolRegistry` + `ToolExecutor` trait。
//!
//! ## 设计选择:泛型 E + enum dispatch(非 Box<dyn ToolExecutor>)
//!
//! `ToolDescriptor<E>` / `ToolRegistry<E>` 使用泛型而非 trait object,
//! 保持零成本抽象。当注册表需要容纳多种执行器类型时,通过一个枚举 E
//! (每个变体持有一种执行器)来汇总——见 `tools/post_tools.rs::PostTool`。
//! 这样 dispatch 走 match 而非 vtable,且整个注册表可在栈上布局。

use async_trait::async_trait;

use crate::modules::mcp::policy::{AuthContext, PolicyEvaluator, RbacPolicy, ToolVisibility};
use crate::modules::mcp::protocol::{CallToolResult, McpProtocolError};

/// MCP 2025-03-26 tool annotations(替代旧版 `require_confirmation`)。
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct ToolAnnotations {
    #[serde(rename = "readOnlyHint", skip_serializing_if = "Option::is_none")]
    pub read_only_hint: Option<bool>,
    #[serde(rename = "destructiveHint", skip_serializing_if = "Option::is_none")]
    pub destructive_hint: Option<bool>,
    #[serde(rename = "idempotentHint", skip_serializing_if = "Option::is_none")]
    pub idempotent_hint: Option<bool>,
    #[serde(rename = "openWorldHint", skip_serializing_if = "Option::is_none")]
    pub open_world_hint: Option<bool>,
}

/// MCP spec 中 hint 是独立可选的;Colophon 约定:工具要么 read-only 要么 destructive,
/// 互斥不共存。这两个构造器编码了该约定。
impl ToolAnnotations {
    /// 标记只读工具(无副作用)。
    #[must_use]
    pub fn read_only() -> Self {
        Self {
            read_only_hint: Some(true),
            destructive_hint: Some(false),
            ..Default::default()
        }
    }

    /// 标记破坏性工具(写/删/不可逆)。
    #[must_use]
    pub fn destructive() -> Self {
        Self {
            read_only_hint: Some(false),
            destructive_hint: Some(true),
            ..Default::default()
        }
    }
}

/// 工具描述符(含名称/annotations/executor)。
pub struct ToolDescriptor<E: ToolExecutor> {
    pub name: &'static str,
    pub description: &'static str,
    pub annotations: ToolAnnotations,
    pub executor: E,
}

impl<E: ToolExecutor> ToolDescriptor<E> {
    pub fn new(
        name: &'static str,
        description: &'static str,
        executor: E,
        annotations: ToolAnnotations,
    ) -> Self {
        Self {
            name,
            description,
            annotations,
            executor,
        }
    }

    /// 提取可见性信息(用于 `PolicyEvaluator`)。
    pub fn visibility(&self) -> ToolVisibility {
        ToolVisibility {
            name: self.name.into(),
            destructive: self.annotations.destructive_hint.unwrap_or(false),
        }
    }
}

/// 工具执行器 trait。
///
/// 返回值约定:协议错误走 `Err`,业务错误走 `Ok(CallToolResult::error)`。
#[async_trait]
pub trait ToolExecutor: Send + Sync {
    async fn call(
        &self,
        args: serde_json::Value,
        ctx: &AuthContext,
    ) -> Result<CallToolResult, McpProtocolError>;
}

/// 工具注册表。
///
/// 泛型 `E` 通常是一个枚举(见 `tools/post_tools.rs::PostTool`),
/// 每个变体持有不同工具的执行器,以此实现"不同工具不同类型 + 零成本 dispatch"。
///
/// 首版 RBAC 内联使用 `RbacPolicy`;ABAC 演进时需引入 `policy: P` 字段。
pub struct ToolRegistry<E: ToolExecutor> {
    tools: Vec<ToolDescriptor<E>>,
}

impl<E: ToolExecutor> ToolRegistry<E> {
    #[must_use]
    pub fn new(tools: Vec<ToolDescriptor<E>>) -> Self {
        Self { tools }
    }

    /// 列出当前 ctx 可见的工具(经 `policy.filter_tools` 过滤)。
    #[must_use]
    pub fn list_visible(&self, ctx: &AuthContext) -> Vec<&ToolDescriptor<E>> {
        let visibilities: Vec<ToolVisibility> =
            self.tools.iter().map(ToolDescriptor::visibility).collect();
        let policy = RbacPolicy;
        let visible_names: std::collections::HashSet<String> = policy
            .filter_tools(&visibilities, ctx)
            .into_iter()
            .map(|t| t.name)
            .collect();
        self.tools
            .iter()
            .filter(|t| visible_names.contains(t.name))
            .collect()
    }

    /// 调用工具(含 defense in depth 二次校验)。
    ///
    /// 即使客户端绕过 `list_visible` 直接 `call`,这里仍会经
    /// `policy.evaluate_call` 拦截越权调用。
    pub async fn invoke(
        &self,
        name: &str,
        args: serde_json::Value,
        ctx: &AuthContext,
    ) -> Result<CallToolResult, McpProtocolError> {
        let tool = self
            .tools
            .iter()
            .find(|t| t.name == name)
            .ok_or(McpProtocolError::MethodNotFound)?;

        // defense in depth:即使客户端绕过 list 直接 call,这里仍拦截
        let policy = RbacPolicy;
        policy.evaluate_call(&tool.visibility(), ctx)?;

        tool.executor.call(args, ctx).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::mcp::policy::{ApiKeyPermission, AuthContext};
    use crate::modules::mcp::protocol::CallToolResult;
    use crate::shared::auth::role::Role;

    struct FakeGetPost;
    struct FakeDeletePost;

    #[async_trait]
    impl ToolExecutor for FakeGetPost {
        async fn call(
            &self,
            _args: serde_json::Value,
            _ctx: &AuthContext,
        ) -> Result<CallToolResult, McpProtocolError> {
            Ok(CallToolResult::text("post"))
        }
    }

    #[async_trait]
    impl ToolExecutor for FakeDeletePost {
        async fn call(
            &self,
            _args: serde_json::Value,
            _ctx: &AuthContext,
        ) -> Result<CallToolResult, McpProtocolError> {
            Ok(CallToolResult::text("deleted"))
        }
    }

    // Option A (enum dispatch): 单个 ToolRegistry<FakeTool> 持有不同执行器变体,
    // 通过 enum 分发保持泛型 E 的零成本抽象(与 post_tools.rs 的 PostTool 设计一致)。
    enum FakeTool {
        Get(FakeGetPost),
        Delete(FakeDeletePost),
    }

    #[async_trait]
    impl ToolExecutor for FakeTool {
        async fn call(
            &self,
            args: serde_json::Value,
            ctx: &AuthContext,
        ) -> Result<CallToolResult, McpProtocolError> {
            match self {
                Self::Get(g) => g.call(args, ctx).await,
                Self::Delete(d) => d.call(args, ctx).await,
            }
        }
    }

    fn make_registry() -> ToolRegistry<FakeTool> {
        let get_post = ToolDescriptor::new(
            "get_post",
            "Get a post by ID",
            FakeTool::Get(FakeGetPost),
            ToolAnnotations::read_only(),
        );
        let delete_post = ToolDescriptor::new(
            "delete_post",
            "Delete a post",
            FakeTool::Delete(FakeDeletePost),
            ToolAnnotations::destructive(),
        );
        ToolRegistry::new(vec![get_post, delete_post])
    }

    #[test]
    fn list_visible_for_readonly_excludes_destructive() {
        let registry = make_registry();
        let ctx = AuthContext {
            api_key_id: "test".into(),
            permission: ApiKeyPermission::ReadOnly,
            role: Role::Member,
        };
        let visible = registry.list_visible(&ctx);
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].name, "get_post");
    }

    #[test]
    fn list_visible_for_readwrite_includes_all() {
        let registry = make_registry();
        let ctx = AuthContext {
            api_key_id: "test".into(),
            permission: ApiKeyPermission::ReadWrite,
            role: Role::Admin,
        };
        let visible = registry.list_visible(&ctx);
        assert_eq!(visible.len(), 2);
    }

    #[tokio::test]
    async fn invoke_unknown_tool_returns_method_not_found() {
        let registry = make_registry();
        let ctx = AuthContext {
            api_key_id: "test".into(),
            permission: ApiKeyPermission::ReadWrite,
            role: Role::Admin,
        };
        let result = registry
            .invoke("nonexistent", serde_json::Value::Null, &ctx)
            .await;
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.code(), -32601); // MethodNotFound
    }

    #[tokio::test]
    async fn invoke_readonly_on_destructive_returns_policy_denied() {
        let registry = make_registry();
        let ctx = AuthContext {
            api_key_id: "test".into(),
            permission: ApiKeyPermission::ReadOnly,
            role: Role::Member,
        };
        let result = registry
            .invoke("delete_post", serde_json::Value::Null, &ctx)
            .await;
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.code(), -32050); // PolicyDenied
    }

    #[tokio::test]
    async fn invoke_readwrite_on_destructive_succeeds() {
        let registry = make_registry();
        let ctx = AuthContext {
            api_key_id: "test".into(),
            permission: ApiKeyPermission::ReadWrite,
            role: Role::Admin,
        };
        let result = registry
            .invoke("delete_post", serde_json::Value::Null, &ctx)
            .await;
        assert!(result.is_ok());
        let call_result = result.unwrap();
        assert!(!call_result.is_error);
        assert!(
            matches!(call_result.content.first(), Some(crate::modules::mcp::protocol::ContentBlock::Text { text }) if text == "deleted")
        );
    }
}
