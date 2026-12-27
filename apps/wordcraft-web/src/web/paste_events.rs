//! The browser's paste events as the framework's clipboard.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use craft::platform::clipboard::{ClipboardBackend, ClipboardError, ClipboardImage, EventClipboard, Flavor, TEXT};

/// The [`EventClipboard`] that the framework reads, shared with the shell. eframe gives the shell the text of a
/// paste event; the framework keeps its clipboard to itself, so the shell offers the text through this handle.
#[derive(Clone)]
pub(super) struct PasteEvents(Arc<Mutex<EventClipboard>>);

impl PasteEvents {
    pub(super) fn new(clipboard: EventClipboard) -> Self {
        Self(Arc::new(Mutex::new(clipboard)))
    }

    /// Offers the text of this frame's paste event, before the pass in which the page runs Paste. A focused text
    /// field still takes the event itself.
    pub(super) fn offer_text(&self, events: &[egui::Event]) {
        let text = events.iter().rev().find_map(|event| if let egui::Event::Paste(text) = event { Some(text) } else { None });
        if let Some(text) = text {
            self.lock().offer(vec![Flavor::new(TEXT, text.clone().into_bytes())]);
        }
    }

    fn lock(&self) -> MutexGuard<'_, EventClipboard> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl ClipboardBackend for PasteEvents {
    fn write(&mut self, flavors: &[Flavor]) -> Result<usize, ClipboardError> {
        self.lock().write(flavors)
    }
    fn read(&mut self, mimes: &[&str], limit: u64) -> Result<Option<Flavor>, ClipboardError> {
        self.lock().read(mimes, limit)
    }
    fn read_image(&mut self, limit: u64) -> Result<Option<ClipboardImage>, ClipboardError> {
        self.lock().read_image(limit)
    }
    fn read_files(&mut self, limit: usize) -> Result<Option<Vec<PathBuf>>, ClipboardError> {
        self.lock().read_files(limit)
    }
    fn has(&mut self, mimes: &[&str]) -> bool {
        self.lock().has(mimes)
    }
    fn readable_any_time(&self) -> bool {
        self.lock().readable_any_time()
    }
    fn offer(&mut self, flavors: Vec<Flavor>) {
        self.lock().offer(flavors);
    }
    fn formats(&mut self) -> Vec<String> {
        self.lock().formats()
    }
    fn take_arrived(&mut self) -> bool {
        self.lock().take_arrived()
    }
}
