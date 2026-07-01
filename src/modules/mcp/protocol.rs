//! JSON-RPC 协议 newtype,隔离 rmcp SDK。

use serde::{Deserialize, Serialize};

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
}
