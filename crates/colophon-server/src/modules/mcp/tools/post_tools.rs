//! post CRUD tools。

use async_trait::async_trait;

use crate::modules::mcp::policy::AuthContext;
use crate::modules::mcp::protocol::{CallToolResult, McpProtocolError};
use crate::modules::mcp::registry::{ToolAnnotations, ToolDescriptor, ToolExecutor};

/// Post 工具枚举(用 enum 包装不同执行器,保持 `ToolRegistry` 泛型单一)。
///
/// 首版只含 Get / Delete 两个变体,作为读写权限分离的范例。
/// 后续 `create_post` / `update_post` 可作为 Task 7.5 扩展(非本计划范围)。
pub enum PostTool {
    Get(GetPostExecutor),
    Delete(DeletePostExecutor),
}

#[async_trait]
impl ToolExecutor for PostTool {
    async fn call(
        &self,
        args: serde_json::Value,
        ctx: &AuthContext,
    ) -> Result<CallToolResult, McpProtocolError> {
        match self {
            Self::Get(e) => e.call(args, ctx).await,
            Self::Delete(e) => e.call(args, ctx).await,
        }
    }
}

impl PostTool {
    /// 返回所有 Post 工具的 ToolDescriptor(供 `ToolRegistry::new` 使用)。
    #[must_use]
    pub fn all_descriptors() -> Vec<ToolDescriptor<PostTool>> {
        vec![
            ToolDescriptor::new(
                "get_post",
                "Get a post by ID or slug",
                PostTool::Get(GetPostExecutor),
                ToolAnnotations::read_only(),
            ),
            ToolDescriptor::new(
                "delete_post",
                "Delete a post by ID",
                PostTool::Delete(DeletePostExecutor),
                ToolAnnotations::destructive(),
            ),
        ]
    }
}

/// `get_post` 执行器。
///
/// 首版无 DB 注入,返回业务错误。L3 集成测试(Task 12)注入真实 `AppState` 后,
/// 此执行器将走 `post::service::get_post` 真实路径。
pub struct GetPostExecutor;

#[async_trait]
impl ToolExecutor for GetPostExecutor {
    async fn call(
        &self,
        args: serde_json::Value,
        _ctx: &AuthContext,
    ) -> Result<CallToolResult, McpProtocolError> {
        let id = args
            .get("id")
            .and_then(|v| v.as_str())
            .ok_or(McpProtocolError::InvalidParams)?;

        // L3 集成测试注入真实 AppState;此处返回 error 因无 DB 连接
        Ok(CallToolResult::error(format!(
            "get_post requires DB connection; id={id}"
        )))
    }
}

/// `delete_post` 执行器。
pub struct DeletePostExecutor;

#[async_trait]
impl ToolExecutor for DeletePostExecutor {
    async fn call(
        &self,
        args: serde_json::Value,
        _ctx: &AuthContext,
    ) -> Result<CallToolResult, McpProtocolError> {
        let id = args
            .get("id")
            .and_then(|v| v.as_str())
            .ok_or(McpProtocolError::InvalidParams)?;

        Ok(CallToolResult::error(format!(
            "delete_post requires DB connection; id={id}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::mcp::policy::{ApiKeyPermission, AuthContext};
    use crate::shared::auth::role::Role;

    fn readonly_ctx() -> AuthContext {
        AuthContext {
            api_key_id: "test".into(),
            permission: ApiKeyPermission::ReadOnly,
            role: Role::Member,
        }
    }

    #[tokio::test]
    async fn get_post_returns_text_result() {
        let executor = GetPostExecutor;
        let args = serde_json::json!({"id": "nonexistent"});
        let result = executor.call(args, &readonly_ctx()).await.unwrap();
        assert!(result.is_error); // post 不存在 → 业务错误
    }

    #[tokio::test]
    async fn get_post_missing_id_returns_invalid_params() {
        let executor = GetPostExecutor;
        let args = serde_json::json!({});
        let result = executor.call(args, &readonly_ctx()).await;
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.code(), -32602); // InvalidParams
    }

    #[tokio::test]
    async fn delete_post_returns_text_result() {
        let executor = DeletePostExecutor;
        let args = serde_json::json!({"id": "nonexistent"});
        let result = executor.call(args, &readonly_ctx()).await.unwrap();
        assert!(result.is_error); // 无 DB 连接 → 业务错误
    }

    #[tokio::test]
    async fn delete_post_missing_id_returns_invalid_params() {
        let executor = DeletePostExecutor;
        let args = serde_json::json!({});
        let result = executor.call(args, &readonly_ctx()).await;
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.code(), -32602); // InvalidParams
    }

    #[test]
    fn all_descriptors_returns_two_tools() {
        let descriptors = PostTool::all_descriptors();
        assert_eq!(descriptors.len(), 2);
        assert_eq!(descriptors[0].name, "get_post");
        assert_eq!(descriptors[1].name, "delete_post");
    }
}
