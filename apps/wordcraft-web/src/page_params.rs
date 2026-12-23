use serde_json::Value;

/// The commands a host page may run: save the document, export it, and go to a place in it.
const HOST_COMMANDS: &[&str] = &["edit.goto", "file.exportPdf", "file.save"];

/// Whether the page around a hosted editor may make this call. It reads the document with
/// `document.inspect` and runs [`HOST_COMMANDS`]; everything else, every other spelling of a
/// command call included, is refused.
pub(super) fn host_may(method: &str, params: &Value) -> bool {
    match method {
        "document.inspect" => true,
        "engine.execute" => params.get("command").and_then(Value::as_str).is_some_and(|command| HOST_COMMANDS.contains(&command)),
        _ => false,
    }
}

pub(super) fn control_params(method: &str, mut params: Value) -> Value {
    // The page helper asks for inline data. A screenshot without a path already returns it.
    if method == "ui.screenshot"
        && let Some(fields) = params.as_object_mut()
        && !fields.contains_key("path")
        && fields.get("data") == Some(&Value::Bool(true))
    {
        fields.remove("data");
    }
    params
}

#[cfg(test)]
mod tests {
    use craft::automation::screenshot::ScreenshotParams;
    use serde_json::json;

    use super::{control_params, host_may};

    #[test]
    fn a_host_page_reads_the_document_and_runs_only_the_named_commands() {
        assert!(host_may("document.inspect", &json!({})));
        for command in ["file.save", "file.exportPdf", "edit.goto"] {
            assert!(host_may("engine.execute", &json!({"command": command})), "{command}");
        }
        for (method, params) in [
            ("engine.execute", json!({"command": "text.insert"})),
            ("engine.execute", json!({"command": "tools.macros"})),
            ("engine.execute", json!({"id": "file.save"})),
            ("engine.execute", json!({})),
            ("command", json!({"command": "file.save"})),
            ("file.save", json!({})),
            ("ui.screenshot", json!({})),
            ("ui.inspect", json!({})),
            ("engine.commands", json!({})),
        ] {
            assert!(!host_may(method, &params), "{method} {params}");
        }
    }

    #[test]
    fn page_helper_requests_the_same_capture_as_a_direct_request() {
        for (helper, direct) in
            [(json!({"data": true}), json!({})), (json!({"data": true, "region": [10, 20, 100, 200]}), json!({"region": [10, 20, 100, 200]}))]
        {
            let params = control_params("ui.screenshot", helper);
            assert_eq!(params, direct);
            assert!(ScreenshotParams::from_params(&params).is_ok());
        }
    }

    #[test]
    fn page_helper_keeps_screenshot_validation() {
        for (input, expected) in [
            (json!({"data": true, "region": [100, 200, 10, 20]}), json!({"region": [100, 200, 10, 20]})),
            (json!({"data": true, "viewport": "other"}), json!({"viewport": "other"})),
            (json!({"data": true, "path": "capture.png"}), json!({"data": true, "path": "capture.png"})),
            (json!({"data": true, "path": null}), json!({"data": true, "path": null})),
            (json!({"data": false}), json!({"data": false})),
            (json!({"data": "true"}), json!({"data": "true"})),
        ] {
            let params = control_params("ui.screenshot", input);
            assert_eq!(params, expected);
            assert!(ScreenshotParams::from_params(&params).is_err());
        }
    }

    #[test]
    fn direct_requests_keep_their_parameters() {
        for (method, params) in [("ui.screenshot", json!({"path": "capture.png"})), ("file.new", json!({"data": true}))] {
            assert_eq!(control_params(method, params.clone()), params);
        }
    }
}
