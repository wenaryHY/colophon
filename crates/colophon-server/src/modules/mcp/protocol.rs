//! JSON-RPC 协议 newtype,隔离 rmcp SDK。

use serde::{Deserialize, Serialize};

/// MCP 协议版本(spec 2025-03-26)。
pub const MCP_PROTOCOL_VERSION: &str = "2025-03-26";

/// JSON-RPC 请求 ID,可以是数字或字符串。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RequestId {
    Number(i64),
    String(String),
}

/// MCP 请求(JSON-RPC 2.0 envelope)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpRequest {
    pub jsonrpc: String,
    pub id: RequestId,
    pub method: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<serde_json::Value>,
}

/// JSON-RPC 协议级错误。
///
/// 错误码遵循 JSON-RPC 2.0 + MCP 2025-03-26 规范。
/// 业务错误不走此类型,走 `CallToolResult.is_error` = true。
///
/// 序列化时通过 [`JsonRpcError`] 出现在线格式上,
/// 产生 `{"code": -32700, "message": "Parse error"}` 形态。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(into = "JsonRpcError", from = "JsonRpcError")]
pub enum McpProtocolError {
    /// -32700:非 JSON 输入
    ParseError,
    /// -32600:缺 method/jsonrpc 字段
    InvalidRequest,
    /// -32601:未知 method 或 tool
    MethodNotFound,
    /// -32602:参数非法
    InvalidParams,
    /// -32603:内部故障
    InternalError,
    /// -32050:权限拒绝(自定义码,避开 -32000 易撞车区间)
    PolicyDenied(String),
}

impl McpProtocolError {
    /// 返回 JSON-RPC error code。
    #[must_use]
    pub fn code(&self) -> i32 {
        match self {
            Self::ParseError => -32700,
            Self::InvalidRequest => -32600,
            Self::MethodNotFound => -32601,
            Self::InvalidParams => -32602,
            Self::InternalError => -32603,
            Self::PolicyDenied(_) => -32050,
        }
    }

    /// 返回人类可读的错误消息。
    #[must_use]
    pub fn message(&self) -> String {
        match self {
            Self::ParseError => "Parse error".into(),
            Self::InvalidRequest => "Invalid Request".into(),
            Self::MethodNotFound => "Method not found".into(),
            Self::InvalidParams => "Invalid params".into(),
            Self::InternalError => "Internal error".into(),
            Self::PolicyDenied(msg) => format!("Policy denied: {msg}"),
        }
    }
}

/// JSON-RPC error 响应体。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonRpcError {
    pub code: i32,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
}

impl From<McpProtocolError> for JsonRpcError {
    fn from(err: McpProtocolError) -> Self {
        Self {
            code: err.code(),
            message: err.message(),
            data: None,
        }
    }
}

impl From<JsonRpcError> for McpProtocolError {
    fn from(err: JsonRpcError) -> Self {
        match err.code {
            -32700 => Self::ParseError,
            -32600 => Self::InvalidRequest,
            -32601 => Self::MethodNotFound,
            -32602 => Self::InvalidParams,
            -32603 => Self::InternalError,
            -32050 => Self::PolicyDenied(err.message),
            // 未知码退化为内部错误;原始 message/data 被丢弃,需在调用方记录日志。
            _ => Self::InternalError,
        }
    }
}

/// MCP content block(text/image/audio/resource)。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ContentBlock {
    #[serde(rename = "text")]
    Text { text: String },
}

/// tools/call 的返回结果。
///
/// 关键:业务错误走 `is_error` = true,不走 JSON-RPC error。
/// 仅协议级错误(未知工具/参数非法)走 `McpProtocolError`。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CallToolResult {
    pub content: Vec<ContentBlock>,
    #[serde(rename = "isError")]
    pub is_error: bool,
}

impl CallToolResult {
    /// 构造成功的文本结果。
    pub fn text(msg: impl Into<String>) -> Self {
        Self {
            content: vec![ContentBlock::Text { text: msg.into() }],
            is_error: false,
        }
    }

    /// `构造业务错误的文本结果(is_error` = true)。
    pub fn error(msg: impl Into<String>) -> Self {
        Self {
            content: vec![ContentBlock::Text { text: msg.into() }],
            is_error: true,
        }
    }
}

/// JSON-RPC 响应 envelope。
///
/// 成功:`result` 有值,`error` 为 None。
/// 协议级错误:`result` 为 None,`error` 有值。
/// 业务错误(tools/call):`result` 有值且 `result.isError = true`,`error` 仍为 None。
#[derive(Debug, Clone, Serialize, Deserialize)]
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

    #[test]
    fn mcp_request_serde_roundtrip() {
        let json = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"test","version":"1.0"}}}"#;
        let req: McpRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.jsonrpc, "2.0");
        assert_eq!(req.id, RequestId::Number(1));
        assert_eq!(req.method, "initialize");
        let serialized = serde_json::to_string(&req).unwrap();
        let reparsed: McpRequest = serde_json::from_str(&serialized).unwrap();
        assert_eq!(req, reparsed);
    }

    #[test]
    fn parse_error_code_is_minus_32700() {
        let err = McpProtocolError::ParseError;
        let json = serde_json::to_string(&err).unwrap();
        assert!(json.contains("\"code\":-32700"));
        assert!(json.contains("\"message\""));
    }

    #[test]
    fn method_not_found_code_is_minus_32601() {
        let err = McpProtocolError::MethodNotFound;
        let json = serde_json::to_string(&err).unwrap();
        assert!(json.contains("\"code\":-32601"));
    }

    #[test]
    fn policy_denied_code_is_minus_32050() {
        let err = McpProtocolError::PolicyDenied("insufficient role".into());
        let json = serde_json::to_string(&err).unwrap();
        assert!(json.contains("\"code\":-32050"));
        assert!(json.contains("insufficient role"));
    }

    #[test]
    fn call_tool_result_success_serializes() {
        let result = CallToolResult::text("post created");
        let json = serde_json::to_string(&result).unwrap();
        assert!(json.contains("\"isError\":false"));
        assert!(json.contains("\"type\":\"text\""));
        assert!(json.contains("post created"));
    }

    #[test]
    fn call_tool_result_error_serializes() {
        let result = CallToolResult::error("post not found");
        let json = serde_json::to_string(&result).unwrap();
        assert!(json.contains("\"isError\":true"));
        assert!(json.contains("post not found"));
    }

    #[test]
    fn protocol_version_const_matches_spec() {
        assert_eq!(MCP_PROTOCOL_VERSION, "2025-03-26");
    }

    #[test]
    fn mcp_response_success_omits_error_field() {
        let resp = McpResponse {
            jsonrpc: "2.0".into(),
            id: RequestId::Number(1),
            result: Some(serde_json::json!({"ok": true})),
            error: None,
        };
        let json = serde_json::to_string(&resp).unwrap();
        assert!(json.contains("\"result\""));
        assert!(!json.contains("\"error\""));
    }

    #[test]
    fn mcp_response_error_omits_result_field() {
        let resp = McpResponse {
            jsonrpc: "2.0".into(),
            id: RequestId::Number(2),
            result: None,
            error: Some(JsonRpcError {
                code: -32601,
                message: "Method not found".into(),
                data: None,
            }),
        };
        let json = serde_json::to_string(&resp).unwrap();
        assert!(json.contains("\"error\""));
        assert!(!json.contains("\"result\""));
        assert!(json.contains("\"code\":-32601"));
    }
}
