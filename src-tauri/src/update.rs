//! Mise à jour depuis les releases GitHub. Le paquet n'est installé que si sa
//! signature correspond à la clé publique inscrite dans l'application.

use crate::airplay::State as Connection;
use serde::Serialize;
use std::sync::Mutex;
use tauri::{AppHandle, State};
use tauri_plugin_updater::{Update, UpdaterExt};

#[derive(Default)]
pub struct Pending(Mutex<Option<Update>>);

#[derive(Serialize)]
pub struct Versions {
    current: String,
    available: Option<String>,
}

#[tauri::command]
pub async fn check_update(app: AppHandle, pending: State<'_, Pending>) -> Result<Versions, String> {
    let found = app
        .updater()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())?;
    let versions = Versions {
        current: app.package_info().version.to_string(),
        available: found.as_ref().map(|u| u.version.clone()),
    };
    *pending.0.lock().unwrap_or_else(|e| e.into_inner()) = found;
    Ok(versions)
}

#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    server: State<'_, crate::App>,
    pending: State<'_, Pending>,
) -> Result<(), String> {
    if server.airplay.status().state == Connection::Connected {
        return Err("Arrêtez la recopie de l'écran avant de mettre à jour.".into());
    }
    let update = pending.0.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let update = update.ok_or("Aucune mise à jour à installer.")?;
    let package = update
        .download(|_, _| {}, || {})
        .await
        .map_err(|_| "Téléchargement de la mise à jour impossible.")?;
    // Arrêté seulement une fois le paquet reçu et vérifié.
    server.airplay.stop();
    update.install(package).map_err(|e| e.to_string())?;
    app.restart()
}
