use serde_json::Value;

/// The commands a host page may run: save the document, export it, and go to a place in it.
const HOST_COMMANDS: &[&str] = &["edit.goto", "file.exportPdf", "file.save"];

/// Whether the page around a hosted editor may make this call. It reads the document with
/// `document.inspect`, runs [`HOST_COMMANDS`] and inserts a [`web_link`]; everything else, every
/// other spelling of a command call included, is refused.
pub(super) fn host_may(method: &str, params: &Value) -> bool {
    match method {
        "document.inspect" => true,
        "engine.execute" => params
            .get("command")
            .and_then(Value::as_str)
            .is_some_and(|command| HOST_COMMANDS.contains(&command) || command == "insert.link" && web_link(&params["params"])),
        _ => false,
    }
}

/// One line of text with a link to a secure web page, and nothing else.
fn web_link(params: &Value) -> bool {
    let text = |name: &str| params.get(name).and_then(Value::as_str).unwrap_or_default();
    params.as_object().is_some_and(|fields| fields.len() == 2)
        && text("url").strip_prefix("https://").is_some_and(|rest| !rest.is_empty())
        && !text("text").trim().is_empty()
        && !text("url").chars().chain(text("text").chars()).any(char::is_control)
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
            ("engine.execute", json!({"command": "insert.link"})),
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
    fn a_host_page_inserts_only_text_with_a_secure_web_link() {
        let may = |params| host_may("engine.execute", &json!({"command": "insert.link", "params": params}));
        assert!(may(json!({"url": "https://example.org/a", "text": "A v. B"})));
        for params in [
            json!(null),
            json!({}),
            json!({"url": "https://example.org/"}),
            json!({"url": "https://", "text": "A"}),
            json!({"url": "http://example.org/", "text": "A"}),
            json!({"url": "javascript:alert(1)", "text": "A"}),
            json!({"url": "https://example.org/", "text": " "}),
            json!({"url": "https://example.org/", "text": "A\nB"}),
            json!({"url": "https://example.org/", "text": 1}),
            json!({"url": "https://example.org/", "text": "A", "top": true}),
            json!({"bookmark": "a", "text": "A"}),
        ] {
            assert!(!may(params.clone()), "{params}");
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
