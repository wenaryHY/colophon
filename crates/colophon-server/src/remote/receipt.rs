use super::{Api, Options, safe_id, sync::PushStats};
use serde_json::Value;

fn line(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).collect()
}

pub(super) async fn print(api: &Api, options: &Options, post: &Value, report: &PushStats) {
    let title = line(post["title"].as_str().unwrap_or("Untitled"));
    let status = line(post["status"].as_str().unwrap_or("draft"));
    let revision = post["revision"].as_i64();
    let action = if report.unchanged {
        "unchanged"
    } else {
        "pushed"
    };
    println!(
        "{title}  ·  {status}  ·  revision {}  ·  {action}",
        post["revision"]
    );
    println!(
        "Images (including cover): {} uploaded, {} reused",
        report.uploaded, report.reused
    );

    let (Some(id), Some(rev)) = (post["id"].as_str().and_then(|s| safe_id(s).ok()), revision)
    else {
        return;
    };
    let has = |scope: &str| api.scopes.iter().any(|s| s == scope);
    if has("posts:preview") {
        match api.preview(id).await {
            Ok(preview) => println!(
                "Preview: {}",
                line(preview["url"].as_str().unwrap_or_default())
            ),
            Err(_) => println!("Preview unavailable. Retry with colophon post preview {id}"),
        }
    } else {
        println!("Preview requires posts:preview");
    }
    if !has("posts:publish") {
        println!("Publishing requires posts:publish");
    }
    // Keep the revision guard even for stdin and filenames with shell metacharacters.
    let mut command = String::from("colophon");
    if options.profile != "default" {
        command.push_str(" --profile ");
        command.push_str(&options.profile);
    }
    if options.url.is_some() {
        command.push_str(" --url ");
        command.push_str(&api.url);
    }
    println!("{command} post publish --revision {rev} {id}");
}
