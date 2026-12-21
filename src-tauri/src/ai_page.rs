//! What the AI assistant can do in the page of a service: read it, list
//! what can be clicked or written in, and act on it.

use std::{sync::Mutex, time::Duration};

use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Manager, Runtime};

use crate::{
    ai::AiAccess,
    config::ConfigStore,
    error::{AppError, AppResult},
    views::service_label,
};

const SCRIPT: &str = include_str!("ai_page.js");
/// Tells the label of a listed control before an action on it is approved;
/// never offered to a model.
pub const DESCRIBE_TOOL: &str = "describe_element";
const TIMEOUT: Duration = Duration::from_secs(15);

/// A tool the assistant can call, as described to the model.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub parameters: Value,
}

fn object(properties: Value, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

/// The tools the assistant gets for a service with `access`.
pub fn tools(access: AiAccess) -> Vec<ToolSpec> {
    let mut tools = Vec::new();
    if !access.can_read() {
        return tools;
    }
    tools.push(ToolSpec {
        name: "read_page",
        description: "Read the visible text of the page open in the service, its title, its address and the text the user selected. Long pages come in parts: pass the returned next_start as start to read the next part.",
        parameters: object(
            json!({ "start": { "type": "integer", "minimum": 0, "description": "Character to start from (0 by default)." } }),
            &[],
        ),
    });
    tools.push(ToolSpec {
        name: "list_elements",
        description: "List the links, buttons, fields and other controls of the page, each with a numeric id for the other tools. Ids change on every call. By default only controls on screen are listed.",
        parameters: object(
            json!({
                "query": { "type": "string", "description": "Only controls whose label, value or link contains this text." },
                "everywhere": { "type": "boolean", "description": "Also list controls outside the screen." }
            }),
            &[],
        ),
    });
    if !access.can_act() {
        return tools;
    }
    tools.push(ToolSpec {
        name: "click",
        description: "Click a control listed by list_elements.",
        parameters: object(
            json!({ "element_id": { "type": "integer" } }),
            &["element_id"],
        ),
    });
    tools.push(ToolSpec {
        name: "type_text",
        description: "Write text in a field or editor listed by list_elements. It does not send anything: press Enter or click the send button for that.",
        parameters: object(
            json!({
                "element_id": { "type": "integer" },
                "text": { "type": "string" },
                "replace": { "type": "boolean", "description": "Replace what the field holds instead of adding to it." }
            }),
            &["element_id", "text"],
        ),
    });
    tools.push(ToolSpec {
        name: "press_key",
        description: "Press a key in a control listed by list_elements, or where the focus is.",
        parameters: object(
            json!({
                "key": { "type": "string", "enum": ["Enter", "Escape", "Tab", "Backspace", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", " "] },
                "element_id": { "type": "integer" },
                "shift": { "type": "boolean" },
                "ctrl": { "type": "boolean" }
            }),
            &["key"],
        ),
    });
    tools.push(ToolSpec {
        name: "scroll",
        description: "Scroll the main area of the page, or the area holding a listed control.",
        parameters: object(
            json!({
                "direction": { "type": "string", "enum": ["up", "down", "top", "bottom"] },
                "element_id": { "type": "integer" }
            }),
            &["direction"],
        ),
    });
    tools
}

/// Whether `tool` may run with `access`. Besides the tools offered to the
/// model, the panel reads the selection to offer it as context, and an
/// approval describes the control an action would use.
fn allowed(access: AiAccess, tool: &str) -> bool {
    (tool == SELECTION_TOOL && access.can_read())
        || (tool == DESCRIBE_TOOL && access.can_act())
        || tools(access).iter().any(|t| t.name == tool)
}

/// Tool the panel uses to read the selected text; never offered to the model.
const SELECTION_TOOL: &str = "selection";

/// The script that runs `tool` with `args` in the page.
fn script(tool: &str, args: &Value) -> String {
    let tool = serde_json::to_string(tool).expect("a string serializes");
    let args = if args.is_object() {
        args.clone()
    } else {
        json!({})
    };
    format!("({SCRIPT})({tool}, {args})")
}

/// Reads the JSON string the script returns, as the webview hands it over
/// (itself encoded as JSON).
fn parse_result(raw: &str) -> AppResult<Value> {
    let text: String = serde_json::from_str(raw)
        .map_err(|_| AppError::AiPage("the page returned nothing".into()))?;
    let value: Value =
        serde_json::from_str(&text).map_err(|e| AppError::AiPage(format!("bad result: {e}")))?;
    match value.get("error").and_then(Value::as_str) {
        Some(error) => Err(AppError::AiPage(error.to_string())),
        None => Ok(value),
    }
}

/// Runs a page tool in a loaded service, within what its access allows.
pub async fn run<R: Runtime>(
    app: &AppHandle<R>,
    service_id: &str,
    tool: &str,
    args: &Value,
) -> AppResult<Value> {
    if app
        .try_state::<crate::lock::Lock>()
        .is_some_and(|lock| lock.is_locked())
    {
        return Err(AppError::Locked);
    }
    let access = app
        .state::<ConfigStore>()
        .snapshot()
        .service(service_id)?
        .ai_access;
    if !allowed(access, tool) {
        return Err(AppError::AiAccessDenied);
    }
    let webview = app
        .get_webview(&service_label(service_id))
        .ok_or_else(|| AppError::ServiceNotLoaded(service_id.to_string()))?;
    let (sender, receiver) = tokio::sync::oneshot::channel::<String>();
    let sender = Mutex::new(Some(sender));
    webview.eval_with_callback(script(tool, args), move |result| {
        if let Some(sender) = sender.lock().unwrap().take() {
            let _ = sender.send(result);
        }
    })?;
    let raw = tokio::time::timeout(TIMEOUT, receiver)
        .await
        .map_err(|_| AppError::AiPage("the page did not answer".into()))?
        .map_err(|_| AppError::AiPage("the page did not answer".into()))?;
    parse_result(&raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(access: AiAccess) -> Vec<&'static str> {
        tools(access).iter().map(|t| t.name).collect()
    }

    #[test]
    fn access_decides_the_tools() {
        assert!(names(AiAccess::Off).is_empty());
        assert_eq!(names(AiAccess::Read), ["read_page", "list_elements"]);
        assert_eq!(
            names(AiAccess::Ask),
            [
                "read_page",
                "list_elements",
                "click",
                "type_text",
                "press_key",
                "scroll"
            ]
        );
        assert_eq!(names(AiAccess::Ask), names(AiAccess::Auto));
    }

    #[test]
    fn describing_a_control_is_internal_and_needs_action_access() {
        assert!(!names(AiAccess::Auto).contains(&DESCRIBE_TOOL));
        assert!(SCRIPT.contains(&format!("    {DESCRIBE_TOOL}:")));
        assert!(!allowed(AiAccess::Read, DESCRIBE_TOOL));
        assert!(allowed(AiAccess::Ask, DESCRIBE_TOOL));
        assert!(!allowed(AiAccess::Read, "click"));
    }

    #[test]
    fn every_tool_exists_in_the_page_script() {
        for tool in tools(AiAccess::Auto) {
            let listed = SCRIPT.contains(&format!("    {}:", tool.name))
                || SCRIPT.contains(&format!("    {},", tool.name));
            assert!(listed, "{}", tool.name);
            assert_eq!(tool.parameters["type"], "object");
        }
    }

    #[test]
    fn the_selection_needs_read_access_and_is_not_offered_to_the_model() {
        assert!(!allowed(AiAccess::Off, "selection"));
        for access in [AiAccess::Read, AiAccess::Ask, AiAccess::Auto] {
            assert!(allowed(access, "selection"));
            assert!(!names(access).contains(&"selection"));
        }
        assert!(!allowed(AiAccess::Read, "click"));
        assert!(allowed(AiAccess::Ask, "click"));
        assert!(!allowed(AiAccess::Auto, "eval"));
    }

    #[test]
    fn scripts_embed_their_arguments_as_json() {
        let typed = script("type_text", &json!({ "text": "\")}); alert(1); ({" }));
        assert!(typed.ends_with(r#"("type_text", {"text":"\")}); alert(1); ({"})"#));
        assert!(script("read_page", &Value::Null).ends_with(r#"("read_page", {})"#));
    }

    #[test]
    fn results_are_decoded_twice() {
        assert_eq!(
            parse_result(r#""{\"done\":true}""#).unwrap(),
            json!({ "done": true })
        );
        assert_eq!(
            parse_result(r#""{\"error\":\"element 3 is gone\"}""#)
                .unwrap_err()
                .to_string(),
            "the page tool failed: element 3 is gone"
        );
        assert!(parse_result("").is_err());
        assert!(parse_result("null").is_err());
    }
}
