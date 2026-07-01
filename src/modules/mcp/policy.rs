//! PolicyEvaluator trait + RbacPolicy。

use crate::shared::auth::role::Role;

/// API Key 权限范围(复用 api_key 模块的 permissions 字段)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiKeyPermission {
    /// 只读:不可调用 destructive 工具
    ReadOnly,
    /// 读写:可调用所有工具
    ReadWrite,
}

impl ApiKeyPermission {
    /// 从 api_key.permissions 字段解析。
    pub fn from_db_str(s: &str) -> Self {
        match s {
            "read_only" => Self::ReadOnly,
            "read_write" => Self::ReadWrite,
            _ => Self::ReadOnly, // 未知权限降级为只读
        }
    }
}

/// MCP 鉴权上下文(从 api_key Bearer Token 解析)。
#[derive(Debug, Clone)]
pub struct AuthContext {
    pub api_key_id: String,
    pub permission: ApiKeyPermission,
    pub role: Role,
}

/// 工具可见性信息(用于 filter_tools 测试)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolVisibility {
    pub name: String,
    pub destructive: bool,
}

/// 权限拒绝错误。
#[derive(Debug, Clone)]
pub struct PolicyDenied(pub String);

/// 策略评估器 trait。
///
/// 首版 RbacPolicy 基于 ApiKeyPermission 做 RBAC。
/// 未来 AbacPolicy 可检查 user/resource/env/action 四元组,trait 签名不变。
pub trait PolicyEvaluator {
    /// 过滤工具列表,剥离越权工具(对标 Strapi 行为)。
    fn filter_tools(&self, tools: &[ToolVisibility], ctx: &AuthContext) -> Vec<ToolVisibility>;

    /// call 入口二次校验(defense in depth,防绕过 list 直接 call)。
    fn evaluate_call(
        &self,
        tool: &ToolVisibility,
        ctx: &AuthContext,
    ) -> Result<(), PolicyDenied>;
}

/// 首版 RBAC 策略:基于 ApiKeyPermission 做工具级权限。
pub struct RbacPolicy;

impl PolicyEvaluator for RbacPolicy {
    fn filter_tools(&self, tools: &[ToolVisibility], ctx: &AuthContext) -> Vec<ToolVisibility> {
        match ctx.permission {
            ApiKeyPermission::ReadWrite => tools.to_vec(),
            ApiKeyPermission::ReadOnly => {
                tools.iter().filter(|t| !t.destructive).cloned().collect()
            }
        }
    }

    fn evaluate_call(
        &self,
        tool: &ToolVisibility,
        ctx: &AuthContext,
    ) -> Result<(), PolicyDenied> {
        if tool.destructive && ctx.permission == ApiKeyPermission::ReadOnly {
            return Err(PolicyDenied(format!(
                "read-only key cannot call destructive tool: {}",
                tool.name
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::auth::role::Role;

    #[test]
    fn readonly_filter_strips_destructive_tools() {
        let ctx = AuthContext {
            api_key_id: "test".into(),
            permission: ApiKeyPermission::ReadOnly,
            role: Role::Member,
        };
        let policy = RbacPolicy;
        let destructive = ToolVisibility { name: "delete_post".into(), destructive: true };
        let readonly_tool = ToolVisibility { name: "get_post".into(), destructive: false };
        let tools = vec![destructive, readonly_tool];
        let visible = policy.filter_tools(&tools, &ctx);
        assert!(visible.iter().all(|t| !t.destructive));
        assert!(visible.iter().any(|t| t.name == "get_post"));
    }

    #[test]
    fn readwrite_filter_keeps_all_tools() {
        let ctx = AuthContext {
            api_key_id: "test".into(),
            permission: ApiKeyPermission::ReadWrite,
            role: Role::Admin,
        };
        let policy = RbacPolicy;
        let tools = vec![
            ToolVisibility { name: "delete_post".into(), destructive: true },
            ToolVisibility { name: "get_post".into(), destructive: false },
        ];
        let visible = policy.filter_tools(&tools, &ctx);
        assert_eq!(visible.len(), 2);
    }
}
