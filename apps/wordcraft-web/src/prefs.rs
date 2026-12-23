//! Preferences between visits (#2132): the same [`Prefs`] the desktop app keeps in its settings
//! file (theme, interface size, recent symbols, editing options…), kept by the settings store in the
//! browser's `localStorage`. A value stored by an earlier build under `wordcraft.ui` is imported once.

use craft::settings::SharedSettings;
use wordcraft_ui_egui::prefs::Prefs;

/// Settings for an editor inside a host page: kept in memory for the visit, so nothing about the
/// person or the document (recent files, the author's name, the user dictionary) stays behind in
/// the browser.
pub fn in_memory() -> SharedSettings<Prefs> {
    use craft::settings::{Location, OpenOptions, SettingsStore};

    let (store, _nothing_to_load) = SettingsStore::open_with(OpenOptions::new(Location::Memory));
    SharedSettings::new(store)
}

/// Opens the settings store over the browser's `localStorage`. Changes are written at once on the
/// next tick: a reload or closed tab never runs exit code.
#[cfg(target_arch = "wasm32")]
pub fn open() -> (SharedSettings<Prefs>, craft::settings::LoadReport) {
    use std::sync::Arc;
    use std::time::Duration;

    use craft::settings::{LegacyFile, LocalStorageFiles, Location, OpenOptions, SettingsStore};
    use wordcraft_ui_egui::prefs::legacy_ui_json_slots;

    /// Largest stored value read back (`localStorage` holds about 5 MB per site).
    const MAX_STORED: usize = 4 << 20;
    let options = OpenOptions::new(Location::Dir("wordcraft".into()))
        .files(Arc::new(LocalStorageFiles::new(MAX_STORED)))
        .debounce(Duration::ZERO)
        .legacy(vec![LegacyFile { paths: vec!["wordcraft.ui".into()], parse: legacy_ui_json_slots }]);
    let (store, report) = SettingsStore::open_with(options);
    (SharedSettings::new(store), report)
}

#[cfg(test)]
mod tests {
    /// Changes made in a host page's editor are there for the visit and are written nowhere.
    #[test]
    fn a_host_pages_settings_stay_in_memory() {
        let settings = super::in_memory();
        settings.lock().update(|p| p.author = Some("Synthetic Person".into()));
        settings.lock().tick(std::time::Instant::now());
        assert_eq!(settings.lock().get().author.as_deref(), Some("Synthetic Person"));
        assert_eq!(super::in_memory().lock().get().author, None, "another visit starts clean");
    }
}
