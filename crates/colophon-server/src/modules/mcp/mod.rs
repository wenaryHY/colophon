//! MCP(Model Context Protocol)server 模块。
//!
//! 提供 stdio + HTTP/SSE 双 transport,允许 AI 客户端(Claude Code 等)
//! 通过 JSON-RPC 调用 Colophon 的 CRUD 工具。
//!
//! ## 架构
//! - protocol:JSON-RPC newtype,隔离 rmcp SDK
//! - policy:PolicyEvaluator trait(RBAC 首版,ABAC 演进)
//! - registry:ToolRegistry + `ToolExecutor` trait,动态剥离越权工具
//! - handler:JSON-RPC dispatch(initialize/tools.list/tools.call)
//! - transport:stdio + HTTP/SSE
//! - tools:复用 post/media/tag/category/seo service 层

pub mod handler;
pub mod policy;
pub mod protocol;
pub mod registry;
pub mod tools;
pub mod transport;
