use super::{Api, Options, safe_id, sync::PushStats};
use serde_json::Value;

fn line(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).collect()
}

fn command_prefix(options: &Options, url: &str) -> String {
    let mut command = String::from("colophon");
    if options.profile != "default" {
        command.push_str(" --profile ");
        command.push_str(&options.profile);
    }
    if options.url.is_some() {
        command.push_str(" --url ");
        command.push_str(url);
    }
    command
}

fn preview_retry(command: &str, id: &str) -> String {
    format!("Preview unavailable. Retry with {command} post preview {id}")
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
    let command = command_prefix(options, &api.url);
    let has = |scope: &str| api.scopes.iter().any(|s| s == scope);
    if has("posts:preview") {
        match api.preview(id).await {
            Ok(preview) => println!(
                "Preview: {}",
                line(preview["url"].as_str().unwrap_or_default())
            ),
            Err(_) => println!("{}", preview_retry(&command, id)),
        }
    } else {
        println!("Preview requires posts:preview");
    }
    if !has("posts:publish") {
        println!("Publishing requires posts:publish");
    }
    // Keep the revision guard even for stdin and filenames with shell metacharacters.
    println!("{command} post publish --revision {rev} {id}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_failure_keeps_the_selected_site() {
        let url = "http://127.0.0.1:2002";
        let options = Options {
            profile: "work".into(),
            url: Some(url.into()),
            json: false,
        };
        let command = command_prefix(&options, url);
        assert_eq!(
            preview_retry(&command, "saved"),
            "Preview unavailable. Retry with colophon --profile work --url http://127.0.0.1:2002 post preview saved"
        );
    }
}
