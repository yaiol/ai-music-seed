//! Settings > General: export the settings to a file, and bring such a file back.
//!
//! `data` in the file holds `settings`: the whole of `settings.json` (language, theme, block colours). The `.yams` files
//! are the user's documents, not settings, and stay.

use crate::{
    catalog::{UisBackupError, UisStgBackup, file_name, pack, unpack},
    i18n,
    settings::{self, Settings},
};
use dioxus::prelude::*;
use serde_json::json;
use std::fs;

const APP: &str = env!("CARGO_PKG_NAME");
/// What was there before the last import, in the app's own folder. It is an export like any other: it can be imported.
const KEPT: &str = "before-import.json";

/// What the field says after an export or an import.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Said {
    Imported,
    OtherApp,
    BadFile,
    Failed,
}

/// The text of an export of what is there now.
fn export_text(current: &Settings) -> Option<String> {
    Some(pack(APP, env!("CARGO_PKG_VERSION"), json!({ "settings": serde_json::to_value(current).ok()? })))
}

/// What an export brings, or why it is refused.
fn incoming(text: &str) -> Result<Settings, Said> {
    let data = unpack(APP, text).map_err(|e| match e {
        UisBackupError::OtherApp => Said::OtherApp,
        UisBackupError::NotABackup => Said::BadFile,
    })?;
    data.get("settings").filter(|s| s.is_object()).and_then(|s| serde_json::from_value(s.clone()).ok()).ok_or(Said::BadFile)
}

#[component]
pub fn BackupSetting(mut lang: Signal<String>, mut theme: Signal<String>, mut colors: Signal<[Option<String>; 3]>) -> Element {
    let mut pending = use_signal(|| Option::<Settings>::None);
    // The words are looked up at each render: an import may change the language.
    let mut said = use_signal(|| Option::<Said>::None);
    let current = move || {
        let [treble_color, bass_color, chords_color] = colors.peek().clone();
        Settings { lang: lang.peek().clone(), theme: theme.peek().clone(), treble_color, bass_color, chords_color }
    };
    let code = lang();
    let t = |key: &str| i18n::t(&code, key);
    let (message, failed) = match said() {
        None => (String::new(), false),
        Some(now) => (
            match now {
                Said::Imported => t("msgStgBackupImported"),
                Said::OtherApp => t("msgStgBackupOtherApp"),
                Said::BadFile => t("msgStgBackupBadFile"),
                Said::Failed => t("msgStgBackupFailed"),
            },
            now != Said::Imported,
        ),
    };

    rsx! {
        UisStgBackup {
            label: t("lblStgBackup"),
            hint: t("msgStgBackupHint"),
            btn_export: t("btnStgBackupExport"),
            btn_import: t("btnStgBackupImport"),
            message,
            failed,
            asking: pending.read().is_some(),
            ask_title: t("ttlStgBackupAsk"),
            ask_text: t("msgStgBackupAsk"),
            btn_cancel: t("btnStgBackupCancel"),
            btn_replace: t("btnStgBackupReplace"),
            on_export: move |_| {
                let window = dioxus::desktop::window();
                spawn(async move {
                    said.set(None);
                    let picked = rfd::AsyncFileDialog::new().set_parent(&window.window).set_file_name(file_name(crate::APP_NAME).await).add_filter("JSON", &["json"]).save_file().await;
                    let Some(file) = picked else { return };
                    let written = export_text(&current()).is_some_and(|text| fs::write(file.path(), text).is_ok());
                    if !written {
                        said.set(Some(Said::Failed));
                    }
                });
            },
            on_import: move |_| {
                let window = dioxus::desktop::window();
                spawn(async move {
                    said.set(None);
                    let Some(file) = rfd::AsyncFileDialog::new().set_parent(&window.window).add_filter("JSON", &["json"]).pick_file().await else { return };
                    match fs::read_to_string(file.path()).map_err(|_| Said::BadFile).and_then(|text| incoming(&text)) {
                        Ok(new) => pending.set(Some(new)),
                        Err(why) => said.set(Some(why)),
                    }
                });
            },
            on_replace: move |_| {
                let Some(new) = pending.write().take() else { return };
                // No copy of what is there, no import.
                let kept = settings::folder().zip(export_text(&current())).is_some_and(|(dir, text)| fs::create_dir_all(&dir).is_ok() && fs::write(dir.join(KEPT), text).is_ok());
                if !kept {
                    said.set(Some(Said::Failed));
                    return;
                }
                // They are saved by the app's own effect, like any other change.
                lang.set(new.lang);
                theme.set(new.theme);
                colors.set([new.treble_color, new.bass_color, new.chords_color]);
                said.set(Some(Said::Imported));
            },
            on_cancel: move |_| pending.set(None),
        }
    }
}
