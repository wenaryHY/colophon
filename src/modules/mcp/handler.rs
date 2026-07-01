//! JSON-RPC dispatch。

use crate::modules::mcp::policy::AuthContext;
use crate::modules::mcp::protocol::{
    JsonRpcError, McpProtocolError, McpRequest, RequestId,
};
use crate::modules::mcp::registry::ToolRegistry;
use crate::modules::mcp::tools::post_tools::PostTool;

/// MCP JSON-RPC handler。
///
/// 接收解析后的 [`McpRequest`],按 method 分发到 initialize / tools.list / tools.call。
/// 协议级错误走 `McpResponse.error`,业务错误走 `McpResponse.result.isError = true`。
pub struct McpHandler {
    registry: ToolRegistry<PostTool>,
}

impl McpHandler {
    pub fn new(registry: ToolRegistry<PostTool>) -> Self {
        Self { registry }
    }

    /// 分发 JSON-RPC 请求。
    pub async fn dispatch(&self, req: McpRequest, ctx: &AuthContext) -> McpResponse {
        let result = match req.method.as_str() {
            "initialize" => Ok(self.handle_initialize().await),
            "tools/list" => self.handle_tools_list(ctx).await,
            "tools/call" => self.handle_tools_call(req.params, ctx).await,
            _ => Err(McpProtocolError::MethodNotFound),
        };

        match result {
            Ok(value) => McpResponse {
                jsonrpc: "2.0".into(),
                id: req.id,
                result: Some(value),
                error: None,
            },
            Err(err) => McpResponse {
                jsonrpc: "2.0".into(),
                id: req.id,
                result: None,
                error: Some(err.into()),
            },
        }
    }

    async fn handle_initialize(&self) -> serde_json::Value {
        serde_json::json!({
            "protocolVersion": "2025-03-26",
            "capabilities": {
                "tools": { "listChanged": false }
            },
            "serverInfo": {
                "name": "colophon",
                "version": env!("CARGO_PKG_VERSION")
            }
        })
    }

    async fn handle_tools_list(
        &self,
        ctx: &AuthContext,
    ) -> Result<serde_json::Value, McpProtocolError> {
        let visible = self.registry.list_visible(ctx);
        let tools: Vec<serde_json::Value> = visible
            .iter()
            .map(|t| {
                serde_json::json!({
                    "name": t.name,
                    "description": t.description,
                    "annotations": t.annotations,
                })
            })
            .collect();
        Ok(serde_json::json!({ "tools": tools }))
    }

    async fn handle_tools_call(
        &self,
        params: Option<serde_json::Value>,
        ctx: &AuthContext,
    ) -> Result<serde_json::Value, McpProtocolError> {
        let params = params.ok_or(McpProtocolError::InvalidParams)?;
        let name = params
            .get("name")
            .and_then(|v| v.as_str())
            .ok_or(McpProtocolError::InvalidParams)?;
        let arguments = params
            .get("arguments")
            .cloned()
            .unwrap_or(serde_json::Value::Null);

        let result = self.registry.invoke(name, arguments, ctx).await?;
        // CallToolResult 序列化为 JSON-RPC result 的 content 字段
        let result_json = serde_json::to_value(&result)
            .map_err(|_| McpProtocolError::InternalError)?;
        Ok(result_json)
    }
}

/// JSON-RPC 响应。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct McpResponse {
    pub jsonrpc: String,
    pub id: RequestId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<JsonRpcError>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::mcp::policy::{ApiKeyPermission, AuthContext};
    use crate::modules::mcp::registry::ToolRegistry;
    use crate::modules::mcp::tools::post_tools::PostTool;
    use crate::shared::auth::role::Role;

    fn make_handler() -> McpHandler {
        let registry = ToolRegistry::new(PostTool::all_descriptors());
        McpHandler::new(registry)
    }

    fn readwrite_ctx() -> AuthContext {
        AuthContext {
            api_key_id: "test".into(),
            permission: ApiKeyPermission::ReadWrite,
            role: Role::Admin,
        }
    }

    fn readonly_ctx() -> AuthContext {
        AuthContext {
            api_key_id: "test".into(),
            permission: ApiKeyPermission::ReadOnly,
            role: Role::Member,
        }
    }

    #[tokio::test]
    async fn unknown_method_returns_method_not_found() {
        let handler = make_handler();
        let req = McpRequest {
            jsonrpc: "2.0".into(),
            id: RequestId::Number(1),
            method: "unknown_method".into(),
            params: None,
        };
        let resp = handler.dispatch(req, &readwrite_ctx()).await;
        assert!(resp.error.is_some());
        let error = resp.error.unwrap();
        assert_eq!(error.code, -32601);
    }

    #[tokio::test]
    async fn tools_list_returns_visible_tools() {
        let handler = make_handler();
        let req = McpRequest {
            jsonrpc: "2.0".into(),
            id: RequestId::Number(2),
            method: "tools/list".into(),
            params: None,
        };
        let resp = handler.dispatch(req, &readwrite_ctx()).await;
        assert!(resp.result.is_some());
        let result = resp.result.unwrap();
        let tools = result.get("tools").unwrap().as_array().unwrap();
        assert_eq!(tools.len(), 2); // readwrite 可见 get_post + delete_post
    }

    #[tokio::test]
    async fn tools_list_for_readonly_excludes_destructive() {
        let handler = make_handler();
        let req = McpRequest {
            jsonrpc: "2.0".into(),
            id: RequestId::Number(3),
            method: "tools/list".into(),
            params: None,
        };
        let resp = handler.dispatch(req, &readonly_ctx()).await;
        assert!(resp.result.is_some());
        let result = resp.result.unwrap();
        let tools = result.get("tools").unwrap().as_array().unwrap();
        assert_eq!(tools.len(), 1); // readonly 只可见 get_post
        assert_eq!(tools[0].get("name").unwrap().as_str().unwrap(), "get_post");
    }

    #[tokio::test]
    async fn initialize_returns_protocol_version() {
        let handler = make_handler();
        let req = McpRequest {
            jsonrpc: "2.0".into(),
            id: RequestId::Number(4),
            method: "initialize".into(),
            params: None,
        };
        let resp = handler.dispatch(req, &readwrite_ctx()).await;
        assert!(resp.result.is_some());
        let result = resp.result.unwrap();
        assert_eq!(result.get("protocolVersion").unwrap().as_str().unwrap(), "2025-03-26");
        assert_eq!(result.get("serverInfo").unwrap().get("name").unwrap().as_str().unwrap(), "colophon");
    }

    #[tokio::test]
    async fn tools_call_unknown_tool_returns_method_not_found() {
        let handler = make_handler();
        let req = McpRequest {
            jsonrpc: "2.0".into(),
            id: RequestId::Number(5),
            method: "tools/call".into(),
            params: Some(serde_json::json!({"name": "nonexistent_tool", "arguments": {}})),
        };
        let resp = handler.dispatch(req, &readwrite_ctx()).await;
        assert!(resp.error.is_some());
        assert_eq!(resp.error.unwrap().code, -32601);
    }

    #[tokio::test]
    async fn tools_call_missing_name_returns_invalid_params() {
        let handler = make_handler();
        let req = McpRequest {
            jsonrpc: "2.0".into(),
            id: RequestId::Number(6),
            method: "tools/call".into(),
            params: Some(serde_json::json!({"arguments": {}})),
        };
        let resp = handler.dispatch(req, &readwrite_ctx()).await;
        assert!(resp.error.is_some());
        assert_eq!(resp.error.unwrap().code, -32602);
    }

    #[tokio::test]
    async fn tools_call_missing_params_returns_invalid_params() {
        let handler = make_handler();
        let req = McpRequest {
            jsonrpc: "2.0".into(),
            id: RequestId::Number(7),
            method: "tools/call".into(),
            params: None,
        };
        let resp = handler.dispatch(req, &readwrite_ctx()).await;
        assert!(resp.error.is_some());
        assert_eq!(resp.error.unwrap().code, -32602);
    }

    #[tokio::test]
    async fn tools_call_readonly_on_destructive_returns_policy_denied() {
        let handler = make_handler();
        let req = McpRequest {
            jsonrpc: "2.0".into(),
            id: RequestId::Number(8),
            method: "tools/call".into(),
            params: Some(serde_json::json!({"name": "delete_post", "arguments": {"id": "abc"}})),
        };
        let resp = handler.dispatch(req, &readonly_ctx()).await;
        assert!(resp.error.is_some());
        assert_eq!(resp.error.unwrap().code, -32050); // PolicyDenied
    }

    #[tokio::test]
    async fn tools_call_readwrite_on_get_post_returns_business_error() {
        // get_post stub 无 DB 连接,返回业务错误(is_error=true,但 JSON-RPC 层成功)
        let handler = make_handler();
        let req = McpRequest {
            jsonrpc: "2.0".into(),
            id: RequestId::Number(9),
            method: "tools/call".into(),
            params: Some(serde_json::json!({"name": "get_post", "arguments": {"id": "abc"}})),
        };
        let resp = handler.dispatch(req, &readwrite_ctx()).await;
        assert!(resp.result.is_some(), "business error should be in result, not error");
        let result = resp.result.unwrap();
        assert_eq!(result.get("isError").unwrap().as_bool().unwrap(), true);
    }
}
