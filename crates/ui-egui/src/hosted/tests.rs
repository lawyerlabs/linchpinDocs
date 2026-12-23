use std::sync::Arc;

use craft::platform::open::{DroppedFile, FileIntake};
use egui_kittest::kittest::Queryable as _;
use serde_json::json;
use wordcraft_engine::Session;

use super::{HIDDEN_PAGES, HIDDEN_TABS, PRODUCT, REFUSED};
use crate::{Services, WordApp};

fn app() -> WordApp {
    WordApp::new(Session::new(wordcraft_doc::Document::new()), Services::default()).with_host_page()
}

fn harness(app: WordApp) -> egui_kittest::Harness<'static, WordApp> {
    let mut h = crate::test_harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_eframe(|_| app);
    h.run_steps(3);
    h
}

/// Every text the window shows or gives as a control's name.
fn texts(h: &egui_kittest::Harness<'static, WordApp>) -> Vec<String> {
    use egui_kittest::kittest::NodeT as _;
    h.query_all_by(|_| true)
        .flat_map(|n| {
            let node = n.accesskit_node();
            [node.label(), node.value(), node.description()].into_iter().flatten().collect::<Vec<_>>()
        })
        .collect()
}

/// Upstream's names and places that a hosted window must not show.
fn upstream(texts: &[String]) -> Vec<&String> {
    let words = ["discord", "artcraft.com", "github", "storytold", "check for updates", "ai agent", "wordcraft"];
    texts.iter().filter(|t| words.iter().any(|w| t.to_lowercase().contains(w))).collect()
}

#[test]
fn the_window_shows_nothing_of_upstream_on_any_tab_or_page() {
    let mut h = harness(app());
    let tabs: Vec<String> = h.state().session.ribbon.tabs().iter().map(|t| t.name.clone()).filter(|t| !HIDDEN_TABS.contains(&t.as_str())).collect();
    assert!(tabs.contains(&"Help".to_string()), "{tabs:?}");
    for tab in tabs {
        h.state_mut().run("ui.tab", json!({"tab": tab})).unwrap();
        h.run_steps(2);
        let shown = texts(&h);
        assert!(shown.len() > 20, "{tab}: the window is drawn");
        assert_eq!(upstream(&shown), Vec::<&String>::new(), "{tab}");
        for hidden in HIDDEN_TABS {
            assert!(!shown.iter().any(|t| t == hidden), "{tab}: {hidden} is hidden");
        }
        assert!(!shown.iter().any(|t| t == "Share"), "{tab}: no Share");
    }
    for page in ["info", "saveAs", "print", "export", "options"] {
        h.state_mut().run("ui.backstage", json!({"value": true, "page": page})).unwrap();
        h.run_steps(3);
        let shown = texts(&h);
        assert_eq!(upstream(&shown), Vec::<&String>::new(), "{page}");
        assert!(!shown.iter().any(|t| t == "Agents"), "{page}: no Agents page");
    }
}

#[test]
fn the_ordinary_window_keeps_what_a_hosted_one_hides() {
    let app = WordApp::new(Session::new(wordcraft_doc::Document::new()), Services::default());
    let h = harness(app);
    let shown = texts(&h);
    for kept in ["Share", "Developer", "Citations"] {
        assert!(shown.iter().any(|t| t == kept), "{kept}");
    }
    assert!(!upstream(&shown).is_empty(), "this test's word list finds upstream's names");
}

#[test]
fn a_hidden_file_page_gives_the_document_page() {
    for page in HIDDEN_PAGES {
        let mut h = harness(app());
        h.state_mut().run("ui.backstage", json!({"value": true, "page": page})).unwrap();
        h.run_steps(2);
        assert_eq!(h.state().ui.backstage_page, "info", "{page}");
        crate::backstage::go_to_page(h.state_mut(), page);
        assert_eq!(h.state().ui.backstage_page, "info", "{page} by its keytip");
        assert!(h.state().has_document(), "{page}: the document stays open");
    }
}

#[test]
fn about_names_the_product_and_keeps_the_licence_notice() {
    let mut h = harness(app());
    h.state_mut().run("ui.dialog", json!({"name": "about"})).unwrap();
    h.run_steps(3);
    let shown = texts(&h).join("\n");
    assert!(shown.contains(PRODUCT), "{shown}");
    assert!(shown.contains("MIT OR Apache-2.0. Copyright (c) 2026 ArtCraft Team and the WordCraft contributors."), "{shown}");
    for link in ["discord", "github.com", "getartcraft.com"] {
        assert!(!shown.to_lowercase().contains(link), "{link}: {shown}");
    }
    assert!(crate::credits::without_profiles(crate::credits::credits()).contributors.iter().all(|c| c.profile.is_none()), "no profile links");
}

#[test]
fn refused_commands_change_nothing_whoever_asks() {
    for id in REFUSED {
        let mut a = app();
        let before = (a.session.document_id(), a.session.documents().len());
        assert!(a.run(id, json!({})).is_err(), "{id} by a person");
        assert!(a.execute(id, json!({})).is_err(), "{id} by a script");
        assert!(!crate::app::command_board::command_enabled(&a, id), "{id} is greyed");
        assert_eq!((a.session.document_id(), a.session.documents().len()), before, "{id}");
        assert!(a.canvas.open_url.is_none() && a.has_document(), "{id}");
    }
}

#[test]
fn only_the_host_pages_bytes_open_a_document() {
    let mut a = app();
    assert!(a.run("file.open", json!({})).is_err(), "Ctrl+O");
    assert!(a.run("file.open", json!({"path": "/tmp/other.docx"})).is_err(), "a path");
    let (intake, sender) = FileIntake::new(craft::host::Wake::none());
    a.services.intake = Some(intake);
    let bytes = wordcraft_docx_bytes("From the host page");
    sender.dropped(vec![DroppedFile { path: None, name: "synthetic.docx".into(), bytes: Some(Arc::from(bytes)), handle: None }]);
    a.drain_inbox();
    assert!(a.session.doc.plain_text(wordcraft_doc::StoryRef::Body).contains("From the host page"));
}

/// A one-paragraph Word file.
fn wordcraft_docx_bytes(text: &str) -> Vec<u8> {
    let mut s = Session::new(wordcraft_doc::Document::new());
    s.run("text.insert", &json!({"text": text})).unwrap();
    wordcraft_engine::io::save_bytes("synthetic.docx", &s.doc).unwrap()
}

#[test]
fn a_document_without_a_language_is_checked_as_canadian_english() {
    let mut h = harness(app());
    h.run_steps(2);
    let a = h.state_mut();
    assert_eq!(a.session.doc.styles.default_chr.lang.as_deref(), Some("en-CA"));
    a.run("text.insert", json!({"text": "colour"})).unwrap();
    a.run("select.all", json!({})).unwrap();
    a.run("review.language", json!({"lang": "en-US"})).unwrap();
    let path = a.session.doc.para_paths(wordcraft_doc::StoryRef::Body).remove(0);
    let para = a.session.doc.para(wordcraft_doc::StoryRef::Body, &path).unwrap();
    assert_eq!(para.props_of_char(0).lang.as_deref(), Some("en-US"), "a person can change the selected text's language");
}

#[test]
fn the_product_name_replaces_the_apps_everywhere_but_in_the_licence() {
    let _app = app();
    assert_eq!(crate::i18n::t("Show the Start screen when WordCraft starts"), "Show the Start screen when Linchpin starts");
    let licence = "MIT OR Apache-2.0. Copyright (c) 2026 ArtCraft Team and the WordCraft contributors.";
    assert_eq!(crate::i18n::t(licence), licence);
    crate::i18n::show_product_name(None);
    assert_eq!(crate::i18n::t("Show the Start screen when WordCraft starts"), "Show the Start screen when WordCraft starts");
}
