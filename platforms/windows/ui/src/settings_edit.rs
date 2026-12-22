//! Optimistic Settings edits and reconciliation with the persistence worker.

use std::sync::Arc;

use vibekey_settings::{AppSettings, SettingsRevision, SettingsSnapshot};

/// Applies one user action to either the displayed or the latest persisted settings.
pub(crate) type SettingsEdit = Arc<dyn Fn(AppSettings) -> AppSettings + Send + Sync>;

pub(crate) struct SettingsUpdate {
    pub(crate) snapshot: SettingsSnapshot,
    pub(crate) processed_through: u64,
}

#[derive(Clone)]
pub(crate) struct SettingsView {
    pub(crate) settings: AppSettings,
    revision: SettingsRevision,
    last_edit: u64,
    pending: Vec<(u64, SettingsEdit)>,
}

impl SettingsView {
    pub(crate) fn new(snapshot: &SettingsSnapshot) -> Self {
        Self {
            settings: snapshot.settings.clone(),
            revision: snapshot.revision,
            last_edit: 0,
            pending: Vec::new(),
        }
    }

    pub(crate) fn edit(
        &mut self,
        edit: SettingsEdit,
        submit: impl FnOnce(u64, SettingsEdit) -> bool,
    ) {
        let changed = edit(self.settings.clone());
        if changed == self.settings {
            return;
        }
        let Some(id) = self.last_edit.checked_add(1) else {
            return;
        };
        if submit(id, edit.clone()) {
            self.settings = changed;
            self.last_edit = id;
            self.pending.push((id, edit));
        }
    }

    pub(crate) fn reconcile(&mut self, update: SettingsUpdate) {
        if update.snapshot.revision < self.revision {
            return;
        }
        self.revision = update.snapshot.revision;
        self.pending
            .retain(|(id, _)| *id > update.processed_through);
        self.settings = self
            .pending
            .iter()
            .fold(update.snapshot.settings, |settings, (_, edit)| {
                edit(settings)
            });
    }
}

#[cfg(test)]
mod tests {
    use vibekey_settings::{LanguageMode, ThemeMode};

    use super::*;

    #[test]
    fn snapshots_preserve_later_edits_and_failed_edits_roll_back() {
        let mut disk = SettingsSnapshot::defaults();
        let mut view = SettingsView::new(&disk);
        view.edit(
            Arc::new(|mut settings| {
                settings.appearance.theme = ThemeMode::Dark;
                settings
            }),
            |id, _| id == 1,
        );
        view.edit(
            Arc::new(|mut settings| {
                settings.input.smart_restore = true;
                settings
            }),
            |id, _| id == 2,
        );

        disk.revision = SettingsRevision(2);
        disk.settings.input.language_mode = LanguageMode::English;
        view.reconcile(SettingsUpdate {
            snapshot: disk.clone(),
            processed_through: 1,
        });
        assert_eq!(
            view.settings.appearance.theme,
            disk.settings.appearance.theme
        );
        assert_eq!(view.settings.input.language_mode, LanguageMode::English);
        assert!(view.settings.input.smart_restore);

        view.reconcile(SettingsUpdate {
            snapshot: SettingsSnapshot::defaults(),
            processed_through: 0,
        });
        assert_eq!(view.settings.input.language_mode, LanguageMode::English);
        assert!(view.settings.input.smart_restore);

        disk.revision = SettingsRevision(3);
        disk.settings.input.smart_restore = true;
        view.reconcile(SettingsUpdate {
            snapshot: disk.clone(),
            processed_through: 2,
        });
        assert_eq!(view.settings, disk.settings);
        assert!(view.pending.is_empty());
    }

    #[test]
    fn no_op_edit_does_not_submit_work() {
        let disk = SettingsSnapshot::defaults();
        let mut view = SettingsView::new(&disk);
        view.edit(Arc::new(|settings| settings), |_, _| {
            panic!("no-op edit submitted to the worker")
        });
    }
}
