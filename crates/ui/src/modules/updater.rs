//! Vorbild: src/modules/updater.js
//! Selbstaktualisierung: beim Start leise pruefen, Auto-Update an = still installieren,
//! aus = nachfragen; Befehl `update:check` (Menue "Updates pruefen").
//! Reine Entscheidungen und Texte: entropy_core::updater_logic.
use crate::bus;
use crate::dom::{log, set_timeout};
use crate::ipc;
use crate::modules::dialogs::{ask_yes_no, show_message};
use crate::plugins::updater_active;
use crate::settings::get_setting;
use entropy_core::updater_logic as logic;
use serde::Deserialize;
use wasm_bindgen::JsValue;

#[derive(Deserialize)]
struct UpdateInfo {
    version: String,
    body: Option<String>,
}

pub fn init_updater() {
    bus::register("update:check", |_args| async move {
        check_for_updates().await;
        Ok(JsValue::UNDEFINED)
    });

    if updater_active() && ipc::is_tauri() {
        set_timeout(logic::STARTUP_DELAY_MS, || {
            wasm_bindgen_futures::spawn_local(async {
                let _ = check_on_startup().await;
            });
        });
    }
}

async fn check() -> Result<Option<UpdateInfo>, String> {
    ipc::invoke("update_check", &serde_json::json!({})).await
}

async fn install() -> Result<(), String> {
    ipc::invoke("update_install", &serde_json::json!({})).await
}

/// Beim Start: Auto-Update an -> still herunterladen und installieren, gilt ab
/// dem naechsten Start. Auto-Update aus -> nachfragen. Fehler (z. B. offline)
/// bleiben beim Start still (der Aufrufer verwirft sie).
pub async fn check_on_startup() -> Result<(), String> {
    let Some(update) = check().await? else { return Ok(()) };

    let auto = get_setting("autoUpdate").as_bool();
    if logic::startup_action(auto) == logic::StartupAction::InstallSilently {
        install().await?;
        log(&logic::installed_log(&update.version));
        return Ok(());
    }

    if !ask_yes_no(&logic::startup_ask_text(&update.version)).await {
        return Ok(());
    }
    install().await?;
    show_message(logic::installed_text(), "info").await;
    Ok(())
}

async fn check_for_updates() {
    if !ipc::is_tauri() {
        show_message(logic::NOT_TAURI_TEXT, "info").await;
        return;
    }

    if !updater_active() {
        show_message(logic::INTERN_TEXT, "info").await;
        return;
    }

    let result: Result<(), String> = async {
        let Some(update) = check().await? else {
            show_message(logic::UP_TO_DATE_TEXT, "info").await;
            return Ok(());
        };
        let text = logic::available_text(&update.version, update.body.as_deref());
        if !ask_yes_no(&text).await {
            return Ok(());
        }
        install().await?;
        show_message(logic::installed_text(), "info").await;
        Ok(())
    }
    .await;

    if let Err(msg) = result {
        show_message(&logic::error_text(&msg), "info").await;
    }
}
