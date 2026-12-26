//! Content locked against editing stays as it is, whichever command runs.

use serde_json::{Value, json};
use wordcraft_doc::para::OBJ;
use wordcraft_doc::{Document, Path, Pos, StoryRef};

use crate::{Selection, Session};

fn run(s: &mut Session, id: &str, v: Value) -> Value {
    s.run(id, &v).unwrap_or_else(|e| panic!("{id}: {e}"))
}

fn select(s: &mut Session, a: (usize, usize), b: (usize, usize)) {
    s.sel = Selection { anchor: Pos::body(a.0, a.1), focus: Pos::body(b.0, b.1) };
}

fn text(s: &Session) -> String {
    s.doc.plain_text(StoryRef::Body).replace(OBJ, "")
}

/// Paragraphs "Court" and "Title" locked whole, then "The facts here." with "facts" a field:
/// locked against editing, but it may be deleted.
fn form() -> Session {
    let mut s = Session::new(Document::from_text("Court\nTitle\nThe facts here."));
    select(&mut s, (2, 4), (2, 9));
    run(&mut s, "developer.plainText", json!({"tag": "field"}));
    run(&mut s, "developer.properties", json!({"control": "field", "lockEdit": true}));
    select(&mut s, (0, 0), (1, 5));
    run(&mut s, "developer.richText", json!({"tag": "heading"}));
    run(&mut s, "developer.properties", json!({"control": "heading", "lockEdit": true, "lockDelete": true}));
    s
}

#[test]
fn no_command_changes_locked_content() {
    let w = OBJ.len_utf8();
    let caret = |b: usize, off: usize| ((b, off), (b, off));
    let end = form().doc.para_at(&Pos::body(1, 0)).unwrap().len();
    let cases = [
        // Text at the edge of a block control would be saved inside it.
        ("text.insert", json!({"text": "X"}), caret(0, 0)),
        ("text.insert", json!({"text": "X"}), caret(0, w)),
        ("text.insert", json!({"text": "X"}), caret(1, end)),
        ("edit.paste", json!({"text": "X"}), caret(0, 0)),
        ("edit.paste", json!({"text": "X"}), caret(1, end)),
        ("insert.link", json!({"url": "https://example.org/", "text": "X"}), caret(0, w + 2)),
        ("insert.link", json!({"url": "https://example.org/", "text": "X"}), caret(2, 4 + w + 2)),
        ("insert.table", json!({"rows": 2, "cols": 2}), caret(0, w + 2)),
        ("insert.table", json!({"rows": 2, "cols": 2}), caret(2, 4 + w + 2)),
        ("format.bold", json!({"value": true}), ((0, w), (0, w + 5))),
        ("format.bold", json!({"value": true}), ((2, 0), (2, 4 + w + 3))),
        ("para.align", json!({"value": "right"}), caret(1, 2)),
        ("document.setText", json!({"text": "New"}), caret(2, 0)),
    ];
    for (id, params, (a, b)) in cases {
        let mut s = form();
        select(&mut s, a, b);
        let (before, undo) = (s.doc.clone(), s.undo_depth());
        assert!(s.run(id, &params).is_err(), "{id} at {a:?}: {}", text(&s));
        assert_eq!(s.doc, before, "{id} at {a:?}");
        assert_eq!(s.undo_depth(), undo, "{id} leaves no undo step");
    }
}

#[test]
fn a_locked_table_keeps_its_rows() {
    let mut s = Session::new(Document::from_text("Above\n\nBelow"));
    s.sel = Selection::caret(Pos::body(1, 0));
    run(&mut s, "insert.table", json!({"rows": 2, "cols": 2}));
    let last = s.doc.body.len() - 1;
    select(&mut s, (0, 0), (last, 5));
    run(&mut s, "developer.richText", json!({"tag": "layout"}));
    run(&mut s, "developer.properties", json!({"control": "layout", "lockEdit": true}));
    let table = s.doc.body.iter().position(|b| b.as_table().is_some()).unwrap();
    s.sel = Selection::caret(Pos { path: Path(vec![table as u32, 0, 0, 0]), ..Pos::body(0, 0) });
    let before = s.doc.clone();
    assert!(s.run("table.insertRowBelow", &json!({})).is_err());
    assert_eq!(s.doc, before);
}

#[test]
fn the_text_around_locked_content_can_still_change() {
    let mut s = form();
    // Enter before the heading makes room to type there.
    s.sel = Selection::caret(Pos::body(0, 0));
    run(&mut s, "text.newParagraph", json!({}));
    s.sel = Selection::caret(Pos::body(0, 0));
    run(&mut s, "text.insert", json!({"text": "Draft"}));
    // The paragraph around an inline field.
    s.sel = Selection::caret(Pos::body(3, 0));
    run(&mut s, "text.insert", json!({"text": "All "}));
    run(&mut s, "para.align", json!({"value": "center"}));
    assert_eq!(text(&s), "Draft\nCourt\nTitle\nAll The facts here.");
    run(&mut s, "edit.undo", json!({}));
    run(&mut s, "edit.redo", json!({}));
}

#[test]
fn a_field_that_can_be_deleted_goes_with_its_paragraph() {
    for (tracked, resolve, left) in [(false, None, ""), (true, Some("review.acceptAll"), ""), (true, Some("review.rejectAll"), "The facts here.")] {
        let mut s = form();
        run(&mut s, "review.trackChanges", json!({"value": tracked}));
        let end = s.doc.para_at(&Pos::body(2, 0)).unwrap().len();
        select(&mut s, (2, 0), (2, end));
        run(&mut s, "text.delete", json!({}));
        if let Some(id) = resolve {
            run(&mut s, id, json!({}));
        }
        assert_eq!(text(&s), format!("Court\nTitle\n{left}"), "tracked: {tracked}, {resolve:?}");
    }
}

#[test]
fn a_field_that_can_be_edited_works_inside_locked_text() {
    let mut s = Session::new(Document::from_text("Name: Ana."));
    select(&mut s, (0, 6), (0, 9));
    run(&mut s, "developer.plainText", json!({"tag": "name"}));
    let end = s.doc.para_at(&Pos::body(0, 0)).unwrap().len();
    select(&mut s, (0, 0), (0, end));
    run(&mut s, "developer.richText", json!({"tag": "form"}));
    run(&mut s, "developer.properties", json!({"control": "form", "lockEdit": true}));
    let name = s.doc.control_ranges(StoryRef::Body).into_iter().find(|r| r.control.tag == "name").unwrap();
    s.sel = Selection::caret(name.end);
    run(&mut s, "text.insert", json!({"text": "bel"}));
    assert_eq!(text(&s), "Name: Anabel.");
}

#[test]
fn a_host_can_keep_the_locks() {
    let unlock = json!({"control": "heading", "lockEdit": false, "lockDelete": false});
    let mut s = form();
    s.keep_locks = true;
    let before = s.doc.clone();
    assert!(s.run("developer.properties", &unlock).is_err());
    assert!(s.run("developer.removeControl", &json!({"control": "field"})).is_err());
    assert_eq!(s.doc, before);
    // Without a host that keeps them, the person can unlock and edit.
    s.keep_locks = false;
    run(&mut s, "developer.properties", unlock);
    s.sel = Selection::caret(Pos::body(0, OBJ.len_utf8()));
    run(&mut s, "text.insert", json!({"text": "X"}));
    assert_eq!(text(&s), "XCourt\nTitle\nThe facts here.");
}

#[test]
fn a_link_at_a_prompt_replaces_the_prompt_in_one_undo_step() {
    let mut s = Session::new(Document::from_text("See  here."));
    s.sel = Selection::caret(Pos::body(0, 4));
    run(&mut s, "developer.richText", json!({"tag": "prompt"}));
    run(&mut s, "developer.properties", json!({"control": "prompt", "placeholder": "State the case."}));
    let prompt = text(&s);
    assert!(prompt.len() > "See  here.".len(), "{prompt}");
    let (before, undo) = (s.doc.clone(), s.undo_depth());
    s.sel = Selection::caret(Pos::body(0, 4 + OBJ.len_utf8() + 2));
    run(&mut s, "insert.link", json!({"url": "https://example.org/", "text": "A v. B"}));
    assert_eq!(text(&s), "See A v. B here.");
    assert_eq!(s.undo_depth(), undo + 1);
    run(&mut s, "edit.undo", json!({}));
    assert_eq!(text(&s), prompt);
    assert_eq!(s.doc.body, before.body);
}

#[test]
fn a_hosted_pdf_leaves_out_the_prompts_and_the_document_keeps_them() {
    let pdf_size = |s: &Session, print: bool| {
        let opts = crate::cmd::file::export_options(s, &json!({}));
        let bytes = if print { s.print_pdf(&json!({})).unwrap().0 } else { crate::io::save_bytes_with("a.pdf", &s.doc, None, &opts).unwrap() };
        assert!(bytes.starts_with(b"%PDF-"));
        bytes.len()
    };
    let mut s = Session::new(Document::from_text("First.\n\nLast."));
    s.sel = Selection::caret(Pos::body(1, 0));
    run(&mut s, "developer.richText", json!({"tag": "prompt:case"}));
    run(&mut s, "developer.properties", json!({"control": "prompt:case", "placeholder": "State the case."}));
    assert_eq!(text(&s), "First.\nState the case.\nLast.");

    let before = s.doc.clone();
    let clean = crate::prompts::without_prompts(&s.doc).unwrap().unwrap();
    assert_eq!(clean.plain_text(StoryRef::Body), "First.\nLast.");
    assert_eq!(crate::prompts::without_prompts(&clean).unwrap(), None);
    // Only a hosted editor leaves them out, in a saved PDF and in a print job.
    for print in [false, true] {
        s.keep_locks = false;
        let shown = pdf_size(&s, print);
        s.keep_locks = true;
        assert!(pdf_size(&s, print) < shown);
    }
    assert_eq!(s.doc, before);
    // Text that a person wrote in place of the prompt stays.
    s.sel = Selection::caret(Pos::body(1, OBJ.len_utf8()));
    run(&mut s, "text.insert", json!({"text": "The case."}));
    let text = crate::prompts::without_prompts(&s.doc).unwrap().unwrap_or_else(|| s.doc.clone()).plain_text(StoryRef::Body).replace(OBJ, "");
    assert_eq!(text, "First.\nThe case.\nLast.");
}
