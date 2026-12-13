use crate::recording;
use serde_json::{json, Value};
use std::io;

pub fn run(mut args: impl Iterator<Item = String>) {
    let mode = args.next();
    if mode.as_deref() == Some("--self-check") {
        println!("ftm-hook ok");
        return;
    }
    let event = serde_json::from_reader::<_, Value>(io::stdin().lock());
    #[cfg(any(target_os = "macos", windows))]
    if mode.as_deref() == Some("--antigravity") {
        let event = event.unwrap_or_default();
        let allowed = args.next().as_deref() != Some("--pilot") || args.next()
            .is_some_and(|scope| !scope.is_empty() && event["workspacePaths"] == json!([scope]));
        crate::desktop::hook(&event, allowed);
        return;
    }
    if mode.as_deref() == Some("--pilot") {
        let Some(project) = args.next().filter(|value| !value.is_empty()) else {
            println!("{}", json!({"systemMessage":"文件时光机未指定试用工程。"}));
            return;
        };
        if event.as_ref().is_ok_and(|data| data["cwd"].as_str() != Some(project.as_str())) {
            println!("{{}}");
            return;
        }
    }
    if mode.as_deref() == Some("--recording") {
        let response = match event.as_ref().map(recording::configure) {
            Ok(Ok(data)) => json!({"data": data}),
            Ok(Err(error)) => json!({"error": error.message()}),
            Err(_) => json!({"error": "入口参数无效"}),
        };
        println!("{response}");
        return;
    }
    if event.ok().is_some_and(|event| {
        let result = recording::handle(&event);
        #[cfg(any(target_os = "macos", windows))]
        if matches!(event["hook_event_name"].as_str(), Some("UserPromptSubmit"|"Stop"|"Interrupt"))
            && event["session_id"].is_string() && event["turn_id"].is_string() && crate::desktop::safe_location(&event) {
            crate::desktop::observed(crate::desktop::Host::Codex, &result);
        }
        result.is_ok()
    }) {
        println!("{{}}");
    } else {
        println!("{}", json!({"systemMessage": "文件时光机取样失败。请在右侧面板核对本轮记录。"}));
    }
}
