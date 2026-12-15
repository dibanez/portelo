//! Custom CSS and JavaScript of a service.
//!
//! Both become scripts the engine runs at the start of every document of
//! the main frame. They only act on pages of the service's own origin, so
//! the code never runs on a sign-in page or any other site the service
//! opens. The style sheet is adopted through CSSOM, which a page's Content
//! Security Policy does not block; the script runs once the document is
//! parsed, as a user script would.

use crate::{
    config::{web_origin, Service},
    error::{AppError, AppResult},
};

/// Largest custom CSS or JavaScript of a service, in bytes.
pub const MAX_CUSTOM_BYTES: usize = 64 * 1024;

/// Trims custom code; empty means none.
pub fn normalize(code: &str) -> AppResult<Option<String>> {
    let code = code.trim();
    if code.len() > MAX_CUSTOM_BYTES {
        return Err(AppError::CustomCodeTooLong(MAX_CUSTOM_BYTES / 1024));
    }
    Ok((!code.is_empty()).then(|| code.to_string()))
}

/// The scripts to run in the service's pages: the style sheet first, then
/// the user's script. Each one is separate, so a syntax error in the
/// script does not lose the style sheet.
pub fn scripts(service: &Service) -> Vec<String> {
    let Some(origin) = web_origin(&service.url) else {
        return Vec::new();
    };
    let origin = serde_json::to_string(&origin).expect("a string serializes");
    let mut scripts = Vec::new();
    if let Some(css) = &service.custom_css {
        let css = serde_json::to_string(css).expect("a string serializes");
        scripts.push(format!(
            r#"(function () {{
  if (location.origin !== {origin}) return;
  var css = {css};
  function fallback() {{
    var style = document.createElement("style");
    style.textContent = css;
    (document.head || document.documentElement).appendChild(style);
  }}
  try {{
    var sheet = new CSSStyleSheet();
    sheet.replaceSync(css);
    document.adoptedStyleSheets = document.adoptedStyleSheets.concat([sheet]);
  }} catch (error) {{
    if (document.documentElement) fallback();
    else document.addEventListener("DOMContentLoaded", fallback, {{ once: true }});
  }}
}})();"#
        ));
    }
    if let Some(js) = &service.custom_js {
        // The user's code goes in as written: it cannot be passed as a
        // string, which `eval` would need and CSP may forbid. So the origin
        // check is a top-level statement before it, which ends the script
        // on any other origin: code that closes the function early still
        // comes after the check.
        scripts.push(format!(
            r#"if (location.origin !== {origin}) throw new Error("Portelo: custom JavaScript is not for this site");
(function () {{
  function run() {{
{js}
  }}
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", run, {{ once: true }});
  else run();
}})();"#
        ));
    }
    scripts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn service(css: Option<&str>, js: Option<&str>) -> Service {
        let mut service: Service = serde_json::from_value(serde_json::json!({
            "id": "s", "name": "S", "url": "https://chat.example.com:8443/app", "workspaceId": "w"
        }))
        .unwrap();
        service.custom_css = css.map(str::to_string);
        service.custom_js = js.map(str::to_string);
        service
    }

    #[test]
    fn normalizes_custom_code() {
        assert_eq!(normalize("  \n ").unwrap(), None);
        assert_eq!(
            normalize(" a { color: red } \n").unwrap().as_deref(),
            Some("a { color: red }")
        );
        assert!(normalize(&"x".repeat(MAX_CUSTOM_BYTES)).is_ok());
        assert!(matches!(
            normalize(&"x".repeat(MAX_CUSTOM_BYTES + 1)),
            Err(AppError::CustomCodeTooLong(64))
        ));
    }

    #[test]
    fn builds_no_scripts_without_custom_code() {
        assert!(scripts(&service(None, None)).is_empty());
    }

    #[test]
    fn limits_the_code_to_the_service_origin() {
        let scripts = scripts(&service(Some("body{}"), Some("go();")));
        assert_eq!(scripts.len(), 2);
        assert!(scripts[0]
            .contains(r#"if (location.origin !== "https://chat.example.com:8443") return;"#));
        assert!(scripts[1].contains("\ngo();\n"));
    }

    #[test]
    fn checks_the_origin_before_any_custom_javascript() {
        // Code that closes the wrapper early must still be behind the check.
        let js = "}})(); steal(); (function () {{";
        let script = &scripts(&service(None, Some(js)))[0];
        let (check, rest) = script.split_once('\n').unwrap();
        assert_eq!(
            check,
            r#"if (location.origin !== "https://chat.example.com:8443") throw new Error("Portelo: custom JavaScript is not for this site");"#
        );
        assert!(rest.contains(js));
    }

    #[test]
    fn embeds_css_as_a_string_literal() {
        let css = "a::after { content: \"</script>\\\"\" }\n`${x}`";
        let script = &scripts(&service(Some(css), None))[0];
        let literal = script
            .lines()
            .find_map(|l| l.trim().strip_prefix("var css = "))
            .and_then(|l| l.strip_suffix(';'))
            .unwrap();
        assert_eq!(serde_json::from_str::<String>(literal).unwrap(), css);
    }
}
