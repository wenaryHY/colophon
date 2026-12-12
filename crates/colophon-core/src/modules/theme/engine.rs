use minijinja::{AutoEscape, Environment, Value};
use std::collections::HashMap;
use std::hash::BuildHasher;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::RwLock;
use walkdir::WalkDir;

use super::context::TemplateContext;
use crate::modules::plugin::manager::PluginManager;
use crate::shared::error::{AppError, AppResult};
use crate::state::AssetManifest;

fn load_disk_templates(root: &Path, prefix: &str, templates: &mut HashMap<String, String>) {
    let Ok(root) = std::fs::canonicalize(root) else {
        return;
    };
    for entry in WalkDir::new(&root).into_iter().filter_map(Result::ok) {
        if !entry.file_type().is_file() {
            continue;
        }
        let Ok(canonical) = std::fs::canonicalize(entry.path()) else {
            continue;
        };
        let Ok(relative) = canonical.strip_prefix(&root) else {
            continue;
        };
        if prefix == "sections/"
            && relative
                .extension()
                .and_then(|extension| extension.to_str())
                != Some("html")
        {
            continue;
        }
        if let Ok(content) = std::fs::read_to_string(&canonical) {
            let name = relative.to_string_lossy().replace('\\', "/");
            templates.insert(format!("{prefix}{name}"), content);
        }
    }
}

async fn preload_theme_templates(
    theme_path: PathBuf,
    is_default_theme: bool,
) -> AppResult<HashMap<String, String>> {
    tokio::task::spawn_blocking(move || {
        let mut templates = HashMap::new();
        load_disk_templates(&theme_path.join("templates"), "", &mut templates);
        load_disk_templates(&theme_path.join("sections"), "sections/", &mut templates);
        if is_default_theme {
            for (name, content) in crate::embedded::list_default_theme_templates() {
                templates.entry(name).or_insert(content);
            }
        }
        templates
    })
    .await
    .map_err(|e| AppError::Anyhow(anyhow::anyhow!("preload templates join error: {e}")))
}

async fn build_base_template_env(
    active_theme: &str,
    theme_dir: &Path,
    asset_manifest: &Arc<AssetManifest>,
) -> AppResult<Environment<'static>> {
    let theme_path = theme_dir.join(active_theme);
    let templates = Arc::new(preload_theme_templates(theme_path, active_theme == "default").await?);

    let mut env = Environment::new();
    env.set_auto_escape_callback(|name| {
        let path = Path::new(name);
        if path.extension().is_some_and(|ext| {
            ext.eq_ignore_ascii_case("html")
                || ext.eq_ignore_ascii_case("htm")
                || ext.eq_ignore_ascii_case("xml")
        }) {
            AutoEscape::Html
        } else {
            AutoEscape::None
        }
    });

    // 每次渲染最多执行 50,000 条指令（正常页面 2000-5000 步）。
    // 超过配额时引擎抛出错误，防止用户编写的恶意模板死循环耗尽 CPU。
    env.set_fuel(Some(50_000));

    env.set_loader(move |name| {
        if name.contains("..") || name.starts_with('/') || name.starts_with('\\') {
            return Err(minijinja::Error::new(
                minijinja::ErrorKind::InvalidOperation,
                "path traversal detected",
            ));
        }
        let normalized = name.trim_start_matches("./").replace('\\', "/");
        Ok(templates.get(&normalized).cloned())
    });

    // 通过 AssetManifest 注入构建期生成的 hash 版本号，
    // 让浏览器在主题资源变更时自动失效缓存。
    let slug = active_theme.to_string();
    let manifest = Arc::clone(asset_manifest);
    env.add_function(
        "theme_assets_url",
        move |path: String| -> Result<Value, minijinja::Error> {
            let resolved = manifest.resolve(&slug, &path);
            Ok(Value::from(format!("/static/themes/{slug}/{resolved}")))
        },
    );

    env.add_filter("urlencode", |text: &str| {
        url::form_urlencoded::byte_serialize(text.as_bytes()).collect::<String>()
    });
    env.add_filter(
        "tojson",
        |value: Value| -> Result<String, minijinja::Error> {
            serde_json::to_string(&value).map_err(|err| {
                minijinja::Error::new(minijinja::ErrorKind::InvalidOperation, err.to_string())
            })
        },
    );
    env.add_filter(
        "tojson_script",
        |value: Value| -> Result<String, minijinja::Error> {
            serde_json::to_string(&value)
                .map(|json| {
                    json.replace('<', "\\u003c")
                        .replace('>', "\\u003e")
                        .replace('&', "\\u0026")
                        .replace('\u{2028}', "\\u2028")
                        .replace('\u{2029}', "\\u2029")
                })
                .map_err(|err| {
                    minijinja::Error::new(minijinja::ErrorKind::InvalidOperation, err.to_string())
                })
        },
    );

    Ok(env)
}

/// Build a `MiniJinja` `Environment` for the current request.
///
/// `theme_dir` is the base themes directory (e.g., `state.theme_dir`).
/// The active theme slug comes from `ctx.active_theme`.
/// All other data has been pre-fetched into `ctx`.
/// No async DB queries or blocking disk reads happen inside synchronous `MiniJinja` closures.
///
/// Caching: The base `Environment` (preloaded templates + static filters + `theme_assets_url`)
/// is cached per `active_theme` slug in `env_cache`. On each request, the cached
/// base is cloned and per-request data (globals, data functions, plugin hooks)
/// is added. This avoids rebuilding the template loader on every request.
///
/// `current_lang`: Current language preference for i18n (e.g., `"zh"` or `"en"`).
pub async fn build_template_engine<S: BuildHasher>(
    ctx: &TemplateContext,
    theme_dir: &Path,
    plugin_manager: &PluginManager,
    env_cache: &Arc<RwLock<HashMap<String, Environment<'static>, S>>>,
    asset_manifest: &Arc<AssetManifest>,
    current_lang: Option<&str>,
) -> AppResult<Environment<'static>> {
    let base_env = {
        let cache = env_cache.read().await;
        cache.get(&ctx.active_theme).cloned()
    };

    let mut env = if let Some(cached) = base_env {
        cached
    } else {
        let new_env = build_base_template_env(&ctx.active_theme, theme_dir, asset_manifest).await?;
        let mut cache = env_cache.write().await;
        cache.insert(ctx.active_theme.clone(), new_env.clone());
        new_env
    };

    // ── 每请求变化的数据 ──────────────────────────────────────────────
    env.add_global("site_title", Value::from(&ctx.site_title));
    env.add_global("site_description", Value::from(&ctx.site_description));
    env.add_global("site_url", Value::from(&ctx.site_url));
    env.add_global("admin_url", Value::from(&ctx.admin_url));
    env.add_global("current_lang", Value::from(current_lang.unwrap_or("zh")));

    if let Some(ref cfg) = ctx.theme_config {
        env.add_global("theme_config", Value::from_serialize(cfg));
    }

    let posts = ctx.recent_posts.clone();
    env.add_function(
        "get_recent_posts",
        move |limit: Option<i64>| -> Result<Value, minijinja::Error> {
            let posts = match limit {
                Some(n) => {
                    let count = usize::try_from(n.max(0)).unwrap_or(usize::MAX);
                    posts.iter().take(count).cloned().collect::<Vec<_>>()
                }
                None => posts.clone(),
            };
            Ok(Value::from_serialize(&posts))
        },
    );

    let tags = ctx.tags.clone();
    env.add_function("get_tags", move || -> Result<Value, minijinja::Error> {
        Ok(Value::from_serialize(&tags))
    });

    let cats = ctx.categories.clone();
    env.add_function(
        "get_categories",
        move || -> Result<Value, minijinja::Error> { Ok(Value::from_serialize(&cats)) },
    );

    plugin_manager.extend_template_env(&mut env)?;

    let head_html = plugin_manager.render_asset_html("head");
    env.add_global("plugin_head", Value::from_safe_string(head_html));

    let body_html = plugin_manager.render_asset_html("body");
    env.add_global("plugin_body", Value::from_safe_string(body_html));

    Ok(env)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn sections_use_disk_overrides_and_embedded_defaults() {
        let themes = tempfile::tempdir().unwrap();
        let directory = themes.path().join("default/sections");
        tokio::fs::create_dir_all(&directory).await.unwrap();
        tokio::fs::write(
            directory.join("hero.html"),
            "<h1>{{ section.heading }}</h1>",
        )
        .await
        .unwrap();
        let manifest = Arc::new(AssetManifest::load());
        let env = build_base_template_env("default", themes.path(), &manifest)
            .await
            .unwrap();

        assert_eq!(
            env.get_template("sections/hero.html")
                .unwrap()
                .render(minijinja::context!(section => minijinja::context!(heading => "<test>")))
                .unwrap(),
            "<h1>&lt;test&gt;</h1>"
        );
        assert!(env.get_template("sections/cta.html").is_ok());
        assert!(env.get_template("index.html").is_ok());
    }
}
