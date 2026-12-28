//! New versions: looks for one, downloads it and starts its installer. Nothing is installed without a click.
//! The updater of Tauri only accepts a file signed with our key, and only for the version it was signed for.
use serde::Serialize;
use std::{sync::Mutex, time::Duration};
use tauri::{AppHandle, State, ipc::Channel};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

type R<T> = Result<T, String>;
fn text(e: impl Into<anyhow::Error>) -> String {
    format!("{:#}", e.into())
}
/// Without a network, or with an answer that is not ours, the updater speaks of JSON and addresses.
fn check_error(e: Error) -> String {
    match e {
        Error::ReleaseNotFound | Error::Reqwest(_) | Error::Serialization(_) => {
            t!("GitHub did not answer. Check the network, or try again later.")
        }
        e => text(e),
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// The Microsoft Store does it, or there is no installer for this system.
    Off,
    /// A portable copy: the installer would put a second one elsewhere, so only the web page is offered.
    Page,
    Install,
}
fn mode_of(windows: bool, store: bool, portable: bool) -> Mode {
    match (windows, store, portable) {
        (false, ..) | (_, true, _) => Mode::Off,
        (.., true) => Mode::Page,
        _ => Mode::Install,
    }
}
#[cfg(windows)]
fn from_store() -> bool {
    use windows::Win32::{Foundation::APPMODEL_ERROR_NO_PACKAGE, Storage::Packaging::Appx::GetCurrentPackageFullName};
    let mut len = 0;
    unsafe { GetCurrentPackageFullName(&mut len, None) != APPMODEL_ERROR_NO_PACKAGE }
}
#[cfg(not(windows))]
fn from_store() -> bool {
    false
}

/// Only builds for testing can look elsewhere: the address and the public key.
fn test_source() -> Option<(String, String)> {
    if !cfg!(debug_assertions) {
        return None;
    }
    Some((std::env::var("DQT_UPDATE_URL").ok()?, std::env::var("DQT_UPDATE_KEY").ok()?))
}

#[derive(Default)]
pub struct Updates {
    found: Mutex<Option<Update>>,
    ready: Mutex<Option<(Update, Vec<u8>)>>,
}
#[derive(Serialize)]
pub struct New {
    version: String,
    notes: String,
}

#[tauri::command]
pub fn update_mode() -> Mode {
    if cfg!(debug_assertions) {
        return if test_source().is_some() { Mode::Install } else { Mode::Off };
    }
    mode_of(cfg!(windows), from_store(), crate::portable_dir().is_some())
}

#[tauri::command]
pub async fn update_check(app: AppHandle, s: State<'_, Updates>) -> R<Option<New>> {
    if update_mode() == Mode::Off {
        return Ok(None);
    }
    let mut b = app
        .updater_builder()
        // No limit for the whole download, which may be slow, but for a silent connection
        .configure_client(|c| c.connect_timeout(Duration::from_secs(15)).read_timeout(Duration::from_secs(30)));
    if let Some((url, key)) = test_source() {
        b = b.endpoints(vec![url.parse().map_err(text)?]).map_err(text)?.pubkey(key)
    }
    let found = b.build().map_err(text)?.check().await.map_err(check_error)?;
    let new = found.as_ref().map(|u| New { version: u.version.clone(), notes: u.body.clone().unwrap_or_default() });
    *s.found.lock().unwrap() = found;
    Ok(new)
}

/// Downloads what `update_check` found and checks its signature. Tells the percentage.
#[tauri::command]
pub async fn update_download(s: State<'_, Updates>, progress: Channel<u64>) -> R<()> {
    let update = s.found.lock().unwrap().clone().ok_or_else(|| t!("Look for a new version first."))?;
    let (mut done, mut last) = (0, 0);
    let bytes = update
        .download(
            |n, total| {
                done += n as u64;
                let percent = total.filter(|t| *t > 0).map_or(0, |t| done * 100 / t);
                if percent != last {
                    last = percent;
                    let _ = progress.send(percent);
                }
            },
            || {},
        )
        .await
        .map_err(text)?;
    *s.ready.lock().unwrap() = Some((update, bytes));
    Ok(())
}

/// Starts the installer and ends the app. The installer opens it again.
#[tauri::command(async)]
pub fn update_install(s: State<Updates>) -> R<()> {
    let ready = s.ready.lock().unwrap();
    let (update, bytes) = ready.as_ref().ok_or_else(|| t!("Look for a new version first."))?;
    update.install(bytes).map_err(text)
}

#[test]
fn only_an_installed_copy_updates_itself() {
    assert_eq!(mode_of(true, false, false), Mode::Install);
    assert_eq!(mode_of(true, false, true), Mode::Page);
    assert_eq!(mode_of(true, true, false), Mode::Off);
    assert_eq!(mode_of(true, true, true), Mode::Off);
    assert_eq!(mode_of(false, false, false), Mode::Off);
}
#[cfg(windows)]
#[test]
fn a_program_outside_a_package_is_not_from_the_store() {
    assert!(!from_store());
}
