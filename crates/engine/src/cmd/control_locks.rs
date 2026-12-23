//! Content locked against editing (`w:lock` `contentLocked`, `sdtContentLocked`) stays as it is,
//! whichever command runs.
//!
//! The typing and deleting commands refuse a locked control themselves, with a message that fits
//! (see [`super::controls`]). [`check_after`] is the rule for all commands: [`crate::Session::run`]
//! calls it after each one, and rolls the command back when it says no, like Restrict Editing's
//! check. So a command that inserts, formats or restructures needs no lock check of its own.
//!
//! A block-level control holds whole paragraphs. The model can have text beside its markers, but
//! a file can't: that text is saved inside the control. So it counts as the control's content.
//!
//! shortcut: a local change to WordCraft (linchpin ADR 0001). It suits everyone, so it stays here
//! only until it is sent upstream.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::ops::Range;
use std::sync::Arc;

use wordcraft_doc::control::{ControlKind, ControlRange};
use wordcraft_doc::props::CharProps;
use wordcraft_doc::{Block, ContentControl, Document, InlineObject, Paragraph, StoryRef};

use super::controls::{CANT_DELETE, CANT_EDIT};
use super::paste::each_para;

/// What a control holds.
enum Content<'a> {
    /// A block-level control: its paragraphs and tables, whole.
    Blocks(&'a [Arc<Block>]),
    /// A control inside a paragraph: the text between its markers.
    Text(&'a Paragraph, Range<usize>),
}

/// A control of a document and what it holds.
struct Held<'a> {
    range: ControlRange,
    content: Content<'a>,
}

impl Held<'_> {
    /// The same control before and after a command: by its id, else by its tag and title.
    fn is(&self, other: &Held) -> bool {
        let (a, b) = (&self.range.control, &other.range.control);
        match (a.id, b.id) {
            (None, None) => a.tag == b.tag && a.title == b.title,
            (a, b) => a == b,
        }
    }

    fn holds_the_same(&self, other: &Held) -> bool {
        let shared = match (&self.content, &other.content) {
            // The document is copy-on-write: a block that didn't change has the same address.
            (Content::Blocks(a), Content::Blocks(b)) => a.len() == b.len() && a.iter().zip(*b).all(|(a, b)| Arc::ptr_eq(a, b)),
            (Content::Text(a, ar), Content::Text(b, br)) => std::ptr::eq(*a, *b) && ar == br,
            _ => false,
        };
        // A control that can be deleted can be marked deleted by Track Changes, and unmarked.
        let ignore_revisions = self.range.control.lock.can_delete();
        shared || self.content.plain(ignore_revisions) == other.content.plain(ignore_revisions)
    }
}

impl Content<'_> {
    /// The content without what isn't content: the settings of the controls in it (each locked
    /// control is checked on its own) and, on request, tracked change marks.
    fn plain(&self, ignore_revisions: bool) -> Vec<Block> {
        let mut blocks: Vec<Block> = match self {
            Content::Blocks(b) => b.iter().map(|b| (**b).clone()).collect(),
            Content::Text(p, r) => {
                let mut t = (*p).clone();
                let _ = t.delete(r.end, t.len());
                let _ = t.delete(0, r.start);
                // The paragraph around an inline control isn't in it.
                (t.props, t.mark, t.section) = Default::default();
                vec![Block::Para(t)]
            }
        };
        let unmark = |p: &mut CharProps| (p.ins, p.del, p.fmt_change) = Default::default();
        for b in &mut blocks {
            each_para(b, 0, &mut |p| {
                for o in &mut p.objects {
                    if let InlineObject::ControlStart { control } = o {
                        **control = ContentControl::new(ControlKind::RichText);
                    }
                }
                if ignore_revisions {
                    unmark(&mut p.mark);
                    p.runs.iter_mut().for_each(|r| unmark(&mut r.props));
                }
            });
        }
        blocks
    }
}

fn stories(doc: &Document) -> impl Iterator<Item = StoryRef> + '_ {
    std::iter::once(StoryRef::Body).chain(doc.parts.keys().map(|k| StoryRef::Part(*k)))
}

fn controls(doc: &Document) -> Vec<Held<'_>> {
    let held = |range: ControlRange| {
        let (start, end) = (&range.start, &range.end);
        let blocks = doc.container(start.story, &start.path)?;
        let at = |p: &wordcraft_doc::Pos| p.path.0.last().map(|i| *i as usize);
        let (from, to) = (at(start)?, at(end)?);
        let content = if range.control.block || from != to {
            Content::Blocks(blocks.get(from..=to)?)
        } else {
            Content::Text(blocks.get(from)?.as_para()?, range.content_start().off..end.off)
        };
        Some(Held { range, content })
    };
    stories(doc).flat_map(|s| doc.control_ranges(s)).filter_map(held).collect()
}

/// `doc` with the controls that can be edited inside a locked one emptied: a form's fields can be
/// filled in while the text around them is locked.
fn without_fields(doc: &Document) -> Cow<'_, Document> {
    let mut out = Cow::Borrowed(doc);
    for story in stories(doc) {
        let ranges = doc.control_ranges(story);
        let mut fields: Vec<&ControlRange> = ranges
            .iter()
            .filter(|r| r.control.lock.can_edit() && ranges.iter().any(|q| !q.control.lock.can_edit() && q.start != r.start && q.contains(&r.start)))
            .collect();
        // Last first, so the positions before it stay right; a field in a field goes with it.
        fields.sort_by(|a, b| (&b.start.path, b.start.off).cmp(&(&a.start.path, a.start.off)));
        for r in fields.iter().filter(|r| !fields.iter().any(|q| q.start != r.start && q.contains(&r.start))) {
            let _ = out.to_mut().delete_range(&r.content_start(), &r.end);
        }
    }
    out
}

/// After a command changed `before` into `after`: why it must be rolled back, if it changed,
/// removed or duplicated with changes the content of a control that was locked against editing.
/// A control the person unlocked is free, and one that can be deleted may go whole.
pub fn check_after(before: &Document, after: &Document) -> Result<(), &'static str> {
    let is_locked = |r: &ControlRange| !r.control.lock.can_edit();
    if !stories(before).any(|s| before.control_ranges(s).iter().any(is_locked)) {
        return Ok(());
    }
    let (before, after) = (without_fields(before), without_fields(after));
    let (before, after) = (controls(&before), controls(&after));
    let locked: Vec<&Held> = before.iter().filter(|h| is_locked(&h.range)).collect();
    let mut kept = BTreeSet::new();
    for now in &after {
        let mut was = locked.iter().filter(|h| h.is(now)).peekable();
        if was.peek().is_none() || !is_locked(&now.range) {
            continue;
        }
        if !was.any(|h| h.holds_the_same(now)) {
            return Err(CANT_EDIT);
        }
    }
    for h in locked.iter().filter(|h| !h.range.control.lock.can_delete()) {
        // Each locked control needs one of its own afterwards (two may share an id).
        match after.iter().enumerate().find(|(j, now)| !kept.contains(j) && now.is(h)) {
            Some((j, _)) => kept.insert(j),
            None => return Err(CANT_DELETE),
        };
    }
    Ok(())
}
