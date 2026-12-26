//! What a hosted editor leaves out of a PDF: the prompts of the host page that nobody replaced.

use std::ops::Range;
use std::sync::Arc;

use wordcraft_doc::control::walk_controls;
use wordcraft_doc::para::{InlineObject, OBJ};
use wordcraft_doc::{Block, Blocks, ContentControl, Document, Paragraph};

/// The host page writes an instruction to the person as a placeholder with this tag.
fn is_prompt(control: &ContentControl) -> bool {
    control.showing_placeholder && control.tag.starts_with("prompt:")
}

fn has_prompt(doc: &Document) -> bool {
    let mut found = false;
    for blocks in std::iter::once(&doc.body).chain(doc.parts.values().map(|p| &p.blocks)) {
        walk_controls(blocks, &mut |c| found |= is_prompt(c));
    }
    found
}

/// The prompts that start and end in this paragraph, with their marks.
fn prompts(p: &Paragraph) -> Vec<Range<usize>> {
    let (mut open, mut found) = (Vec::new(), Vec::new());
    for (off, object) in p.objects_with_offsets() {
        match object {
            InlineObject::ControlStart { control } => open.push((off, is_prompt(control))),
            InlineObject::ControlEnd => {
                if let Some((start, true)) = open.pop() {
                    found.push(start..off + OBJ.len_utf8());
                }
            }
            _ => {}
        }
    }
    found
}

fn clean(blocks: &mut Blocks) -> Result<(), String> {
    let mut at = 0;
    while at < blocks.len() {
        let text_at = |i: Option<usize>| i.and_then(|i| blocks.get(i)).is_some_and(|b| matches!(**b, Block::Para(_)));
        let beside_text = text_at(at.checked_sub(1)) || text_at(at.checked_add(1));
        let mut empty = false;
        match Arc::make_mut(&mut blocks[at]) {
            Block::Para(p) => {
                let found = prompts(p);
                for range in found.iter().rev() {
                    p.delete(range.start, range.end).map_err(|e| e.to_string())?;
                }
                // A paragraph that held only a prompt goes, with its number. A cell and the space
                // between tables need a paragraph, and a section ends in one.
                empty = !found.is_empty() && p.text.trim().is_empty() && p.section.is_none() && beside_text;
            }
            Block::Table(t) => {
                for cell in t.rows.iter_mut().flat_map(|row| &mut row.cells) {
                    clean(&mut cell.blocks)?;
                }
            }
        }
        if empty {
            blocks.remove(at);
        } else {
            at += 1;
        }
    }
    Ok(())
}

/// A copy of the document without its prompts, or `None` if it has none. A prompt that cannot be
/// taken out (in a header, a text box or over more than one paragraph) is an error.
pub(crate) fn without_prompts(doc: &Document) -> Result<Option<Document>, String> {
    if !has_prompt(doc) {
        return Ok(None);
    }
    let mut out = doc.clone();
    clean(&mut out.body)?;
    if has_prompt(&out) { Err("a prompt could not be left out; replace it or delete it".into()) } else { Ok(Some(out)) }
}
