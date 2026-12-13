use crate::shared::error::AppError;
use axum::http::Method;

pub const SCOPES: &[&str] = &[
    "posts:drafts",
    "posts:write",
    "posts:publish",
    "posts:delete",
    "posts:preview",
    "media:read",
    "media:write",
    "taxonomy:write",
    "backup:create",
    "backup:restore",
];

#[derive(Clone)]
pub struct Grant {
    pub key_id: String,
    pub scopes: Vec<String>,
    pub restricted: bool,
}

#[must_use]
pub fn valid(raw: &str) -> bool {
    let mut seen = std::collections::HashSet::new();
    raw.split(',')
        .all(|scope| SCOPES.contains(&scope) && seen.insert(scope))
}

impl Grant {
    #[must_use]
    pub fn has(&self, scope: &str) -> bool {
        self.scopes.iter().any(|s| s == scope)
    }

    pub fn check(&self, method: &Method, path: &str) -> Result<(), AppError> {
        let path = path
            .strip_prefix("/api/v1/admin/")
            .ok_or(AppError::Forbidden)?;
        let allowed = match (method.as_str(), path) {
            ("GET", "capabilities") => true,
            ("GET", "posts" | "posts/{id}") => self.has("posts:drafts"),
            ("POST", "posts") => self.has("posts:write"),
            ("PATCH", "posts/{id}") => {
                self.has("posts:drafts") && (self.has("posts:write") || self.has("posts:publish"))
            }
            ("DELETE", "posts/{id}") => self.has("posts:delete"),
            ("POST", "posts/{id}/preview-token") => {
                self.has("posts:drafts") && self.has("posts:preview")
            }
            ("GET", "media" | "media/{id}" | "media/categories") => self.has("media:read"),
            ("POST", "media" | "media/categories")
            | ("PATCH", "media/{id}" | "media/{id}/category" | "media/categories/{id}") => {
                self.has("media:write")
            }
            ("POST", "categories" | "tags")
            | ("PATCH" | "DELETE", "categories/{id}" | "tags/{id}") => self.has("taxonomy:write"),
            ("POST", "backup") => self.has("backup:create"),
            ("POST", "backup/restore") => self.has("backup:restore"),
            _ => false,
        };
        if allowed {
            Ok(())
        } else {
            Err(AppError::Forbidden)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scopes_are_exact_and_deny_unknown_routes() {
        for invalid in [
            "",
            "posts:*",
            "posts:write,posts:write",
            "read_write,posts:write",
        ] {
            assert!(!valid(invalid));
        }
        let grant = Grant {
            key_id: String::new(),
            scopes: vec!["posts:write".into()],
            restricted: true,
        };
        assert!(grant.check(&Method::POST, "/api/v1/admin/posts").is_ok());
        for (method, path) in [
            (Method::GET, "posts"),
            (Method::DELETE, "posts/{id}"),
            (Method::POST, "api-keys"),
            (Method::POST, "posts/{id}/revisions/{rev_id}/restore"),
        ] {
            assert!(
                grant
                    .check(&method, &format!("/api/v1/admin/{path}"))
                    .is_err()
            );
        }
    }
}
