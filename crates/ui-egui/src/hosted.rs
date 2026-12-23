//! The editor inside a host page (Linchpin's Draft): the page owns the document, so the editor
//! offers nothing that replaces it, leaves the page, or belongs to upstream WordCraft (community,
//! updates, agents), and it shows the product's name.
//!
//! [`WordApp::with_host_page`] turns it on. One list of refused commands serves every way to run
//! one: buttons, menus and the command search grey them (`command_board::gate`), and `run` and
//! `execute` refuse them, whoever asks.
//!
//! shortcut: a local change to WordCraft (linchpin ADR 0001). Only an editor inside Linchpin needs
//! it, so it stays here; the edits to upstream's files are one-line calls into this module.

use serde_json::Value;

use crate::WordApp;

/// The product's name in the interface and in the files a hosted editor writes.
pub const PRODUCT: &str = "Linchpin";

/// Who signs comments and tracked changes when the host page named nobody.
const DEFAULT_AUTHOR: &str = "Linchpin User";

/// The proofing language of a document that names none: Draft documents are for Ontario courts.
const DEFAULT_LANGUAGE: &str = "en-CA";

/// Commands a hosted editor doesn't have.
const REFUSED: &[&str] = &[
    // Another document in the place of the host's, or none at all.
    "file.new",
    "file.newFromTemplate",
    "file.listTemplates",
    "file.saveTemplate",
    "file.close",
    "file.closeDocument",
    "file.recover",
    "mailings.envelopes",
    "mailings.finish",
    "mailings.labels",
    "mailings.printDocuments",
    "ui.fileBrowser",
    "ui.openFileDialog",
    "ui.saveAsTemplate",
    "ui.startScreen",
    "view.newWindow",
    // Upstream's community, updates and system integration.
    "file.share",
    "help.checkForUpdates",
    "ui.checkForUpdates",
    "ui.discord",
    "ui.makeDefaultApp",
];

/// Ribbon tabs a hosted editor doesn't show. Developer edits the content controls that hold the
/// court's text, and Citations needs a desktop program.
const HIDDEN_TABS: &[&str] = &["Citations", "Developer"];

/// File pages a hosted editor doesn't show: they list or open other documents.
const HIDDEN_PAGES: &[&str] = &["home", "new", "open", "recover", "close"];

/// The File page a hosted editor opens on.
pub(crate) const FIRST_PAGE: &str = "info";

impl WordApp {
    /// Runs the editor for a host page: the page's locked text stays locked, and what a hosted
    /// editor doesn't have is hidden and refused.
    #[must_use]
    pub fn with_host_page(mut self) -> Self {
        self.hosted = true;
        self.session.keep_locks = true;
        self.session.author = DEFAULT_AUTHOR.into();
        self.session.prefs.default_language = Some(DEFAULT_LANGUAGE.into());
        crate::i18n::show_product_name(Some(PRODUCT));
        self
    }

    /// Whether this editor runs inside a host page.
    #[must_use]
    pub fn is_hosted(&self) -> bool {
        self.hosted
    }

    /// Whether the command `id` is one this editor doesn't have.
    pub(crate) fn hosted_without(&self, id: &str) -> bool {
        self.hosted && REFUSED.contains(&id)
    }

    /// Why a hosted editor refuses `id` with `params`. Open takes the bytes the host page sends and
    /// nothing else.
    pub(crate) fn hosted_refusal(&self, id: &str, params: &Value) -> Option<String> {
        let other_file = self.hosted && id == "file.open" && params.get("data").and_then(Value::as_str).is_none();
        (other_file || self.hosted_without(id)).then(|| tl!("This command isn't available here.").to_string())
    }

    /// Whether the ribbon shows the tab `name`.
    pub(crate) fn offers_tab(&self, name: &str) -> bool {
        !(self.hosted && HIDDEN_TABS.contains(&name))
    }

    /// Whether File shows the page `id`.
    pub(crate) fn offers_page(&self, id: &str) -> bool {
        !(self.hosted && HIDDEN_PAGES.contains(&id))
    }

    /// Whether the community button and links show.
    pub(crate) fn shows_community(&self) -> bool {
        self.ui.show_discord && !self.hosted
    }
}

#[cfg(test)]
mod tests;
