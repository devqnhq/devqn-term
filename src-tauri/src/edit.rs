//! Edits a server file with a program of this computer: download, open, and upload after every save.
use crate::files::{self, Fs, Progress};
use anyhow::{Context, Result, bail};
use serde::Serialize;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, Mutex},
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Clone, Serialize)]
struct Edited {
    tab: String,
    name: String,
    /// Empty when the upload worked.
    error: String,
}

/// When a file was written, and its size.
type Stamp = (std::time::SystemTime, u64);
/// The copy of a server file on this computer. Opened again, the same copy is used: with two of them, the one saved
/// last would silently replace the other on the server.
struct Copy {
    file: PathBuf,
    /// As it is on the server. None before the first download. Locked while the file goes up or down.
    last: tokio::sync::Mutex<Option<Stamp>>,
}
/// By tab and path.
// ponytail: the same server in two tabs still has two copies; use the address of the server as key if that matters
static COPIES: LazyLock<Mutex<HashMap<(String, String), Arc<Copy>>>> = LazyLock::new(Default::default);

/// Opening these would run them.
const PROGRAMS: &[&str] = &[
    "exe",
    "com",
    "bat",
    "cmd",
    "scr",
    "pif",
    "msi",
    "msp",
    "lnk",
    "url",
    "hta",
    "js",
    "jse",
    "vbs",
    "vbe",
    "wsf",
    "wsh",
    "ps1",
    "reg",
    "jar",
    "app",
    "command",
    "desktop",
    "cpl",
    // Interpreters that open their scripts by themselves
    "py",
    "pyw",
    "pyc",
    "pyz",
    "pyzw",
    "rb",
    "rbw",
    "pl",
    "sh",
    "bash",
    "csh",
    "tcl",
    "vb",
    "psm1",
    "ps1xml",
    "psc1",
    "ws",
    "wsc",
    "sct",
    "shb",
    "shs",
    "ahk",
    "jnlp",
    "xll",
    "xlam",
    "ppam",
    // Installers, consoles, shortcuts and disk images of Windows
    "msc",
    "msu",
    "mst",
    "msix",
    "msixbundle",
    "appx",
    "appxbundle",
    "appinstaller",
    "application",
    "appref-ms",
    "chm",
    "hlp",
    "inf",
    "scf",
    "gadget",
    "diagcab",
    "settingcontent-ms",
    "library-ms",
    "search-ms",
    "website",
    "rdp",
    "iso",
    "img",
    "vhd",
    "vhdx",
    // macOS and Linux
    "pkg",
    "mpkg",
    "dmg",
    "tool",
    "workflow",
    "terminal",
    "scpt",
    "action",
    "run",
    "appimage",
    "deb",
    "rpm",
];

/// In place of an editor: Windows asks which program to use. No program can have this name.
const ASK: &str = "?";

/// The list of Windows also offers what runs the file, such as Python. Only a program the user named is safe.
fn would_run(editor: &str, ext: &str) -> bool {
    (editor.is_empty() || editor == ASK) && PROGRAMS.contains(&ext)
}

pub async fn open(app: AppHandle, dir: PathBuf, tab: String, fs: Fs, path: String, editor: String) -> Result<()> {
    let name = files::safe_name(path.rsplit('/').next().unwrap_or(&path));
    let ext = Path::new(&name).extension().unwrap_or_default().to_string_lossy().to_lowercase();
    if would_run(&editor, &ext) {
        bail!(t!("This kind of file would run as a program. Choose an editor in Settings, or use the built-in one."))
    }
    let copy = {
        let mut all = COPIES.lock().unwrap();
        let new = || {
            Arc::new(Copy { file: dir.join(uuid::Uuid::new_v4().to_string()).join(&name), last: Default::default() })
        };
        all.entry((tab.clone(), path.clone())).or_insert_with(new).clone()
    };
    let file = copy.file.clone();
    {
        let mut last = copy.last.lock().await;
        let now = changed(&file).await;
        // What was saved here and is not on the server yet stays
        if now.is_none() || now == *last {
            let dir = file.parent().context("edit")?;
            tokio::fs::create_dir_all(dir).await?;
            // Not over the copy: half a file there would be uploaded
            let part = dir.join(uuid::Uuid::new_v4().to_string());
            let r = files::copy(&fs, &path, &Fs::Local, &part.to_string_lossy(), 0, &Progress::silent()).await;
            let r = match r {
                Ok(()) => put_in_place(&part, &file, now).await,
                Err(e) => Err(e),
            };
            let _ = tokio::fs::remove_file(&part).await;
            let first = last.is_none();
            if let Some(new) = r? {
                *last = Some(new)
            }
            if first {
                tokio::spawn(watch(app.clone(), copy.clone(), tab, path, name));
            }
        }
    }
    if editor.is_empty() {
        tauri_plugin_opener::open_path(&file, None::<&str>)?
    } else {
        // The question of Windows waits for an answer
        tokio::task::spawn_blocking(move || start(&app, &editor, &file)).await??
    }
    Ok(())
}

/// Puts what was downloaded in the place of the copy, which was `was` before the download. None when somebody saved the
/// copy meanwhile: that is newer, and still has to go to the server.
async fn put_in_place(part: &Path, file: &Path, was: Option<Stamp>) -> Result<Option<Stamp>> {
    // Taken before the move, which keeps it. Afterwards it could already be the stamp of a save
    let new = changed(part).await.context(t!("The file could not be downloaded."))?;
    if changed(file).await != was {
        return Ok(None);
    }
    if let Err(e) = tokio::fs::rename(part, file).await {
        // A program holds the copy. Fine if nothing changed, but old text must not be edited as if it were the new one
        let same = matches!((tokio::fs::read(part).await, tokio::fs::read(file).await), (Ok(a), Ok(b)) if a == b);
        if same && changed(file).await == was {
            return Ok(was);
        }
        return Err(e).context(t!("The file is open in another program. Close it there first."));
    }
    Ok(Some(new))
}

/// Uploads after every save, until the app quits: the editor may stay open longer than the connection.
async fn watch(app: AppHandle, copy: Arc<Copy>, tab: String, path: String, name: String) {
    let here = copy.file.to_string_lossy().into_owned();
    let mut told = None;
    loop {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let Some(now) = changed(&copy.file).await else { continue };
        if Some(now) == *copy.last.lock().await {
            continue;
        }
        // Some editors write in several steps
        tokio::time::sleep(Duration::from_millis(400)).await;
        let mut last = copy.last.lock().await;
        if changed(&copy.file).await != Some(now) || Some(now) == *last {
            continue;
        }
        let r = match crate::fs_of(&app.state(), &tab).await {
            Ok(fs) => {
                crate::keeping(&app.state(), &tab, &fs, &path, async |fs| {
                    files::copy(&Fs::Local, &here, fs, &path, 0, &Progress::silent()).await
                })
                .await
            }
            Err(e) => Err(anyhow::anyhow!(e)),
        };
        let error = r.err().map(|e| format!("{e:#}")).unwrap_or_default();
        if error.is_empty() {
            *last = Some(now)
        } else if told.replace(now) == Some(now) {
            continue; // keep trying, but complain only once
        }
        let _ = app.emit("edited", Edited { tab: tab.clone(), name: name.clone(), error });
    }
}

/// Opens a file of this computer in the chosen editor.
pub fn start(app: &AppHandle, editor: &str, file: &Path) -> Result<()> {
    if cfg!(windows) && editor == ASK {
        return ask(app, file);
    }
    let mut run = std::process::Command::new(editor);
    if cfg!(target_os = "macos") && editor.trim_end_matches('/').ends_with(".app") {
        // An app of macOS is a folder
        run = std::process::Command::new("open");
        run.args(["-a", editor]);
    }
    run.arg(file).spawn().with_context(|| t!("Cannot start {0}", editor))?;
    Ok(())
}

/// The "Open with" window of Windows, which also starts the program. Windows 11 does not tell when the user closed it.
#[cfg(windows)]
fn ask(app: &AppHandle, file: &Path) -> Result<()> {
    use windows::{
        Win32::{
            Foundation::ERROR_CANCELLED,
            System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize},
            UI::Shell::{OAIF_EXEC, OAIF_HIDE_REGISTRATION, OPENASINFO, SHOpenWithDialog},
        },
        core::{HRESULT, HSTRING, PCWSTR},
    };
    let (app, name) = (app.clone(), HSTRING::from(file));
    // A thread of its own, because the shell wants COM in the mode of a window, and the threads of tokio are shared
    let asked = std::thread::spawn(move || {
        let window = app.get_webview_window("main").and_then(|w| w.hwnd().ok());
        let what = OPENASINFO {
            pcszFile: PCWSTR(name.as_ptr()),
            pcszClass: PCWSTR::null(),
            oaifInFlags: OAIF_EXEC | OAIF_HIDE_REGISTRATION,
        };
        // SAFETY: the name lives until the call returns, and COM is closed on the thread that opened it
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).ok()?;
            let r = SHOpenWithDialog(window, &what);
            CoUninitialize();
            r
        }
    });
    match asked.join().map_err(|_| anyhow::anyhow!("SHOpenWithDialog"))? {
        Err(e) if e.code() == HRESULT::from_win32(ERROR_CANCELLED.0) => Ok(()),
        r => Ok(r?),
    }
}
#[cfg(not(windows))]
fn ask(_: &AppHandle, _: &Path) -> Result<()> {
    unreachable!()
}

/// Deletes copies nobody has touched for a week.
pub fn clean(dir: &Path) {
    let week = Duration::from_secs(7 * 24 * 3600);
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let old = |p: &Path| {
            p.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t > week)
        };
        let mut files = std::fs::read_dir(e.path()).into_iter().flatten().flatten();
        if old(&e.path()) && files.all(|f| old(&f.path())) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

async fn changed(p: &Path) -> Option<Stamp> {
    let m = tokio::fs::metadata(p).await.ok()?;
    Some((m.modified().ok()?, m.len()))
}

#[test]
fn a_script_of_a_server_opens_only_in_a_program_the_user_named() {
    assert!(would_run("", "js") && would_run(ASK, "js") && !would_run("code", "js"));
    assert!(!would_run("", "txt") && !would_run(ASK, "txt"));
}
#[test]
fn knows_what_would_run() {
    for e in ["exe", "py", "pyw", "msc", "chm", "msix", "appref-ms"] {
        assert!(PROGRAMS.contains(&e), "{e}")
    }
    assert!(!["txt", "conf", "json", "php", "docx"].iter().any(|e| PROGRAMS.contains(e)));
}
#[tokio::test]
async fn a_save_during_the_download_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let (part, file) = (dir.path().join("part"), dir.path().join("file"));
    std::fs::write(&file, "old").unwrap();
    let was = changed(&file).await;
    std::fs::write(&part, "from the server").unwrap();
    std::fs::write(&file, "saved by the user").unwrap();
    assert_eq!(put_in_place(&part, &file, was).await.unwrap(), None);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "saved by the user");

    // Nobody saved: the new text comes, and does not count as a save
    let new = put_in_place(&part, &file, changed(&file).await).await.unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "from the server");
    assert_eq!(new, changed(&file).await);
}
#[cfg(windows)]
#[tokio::test]
async fn old_text_is_not_opened_as_if_it_were_new() {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = tempfile::tempdir().unwrap();
    let (part, file) = (dir.path().join("part"), dir.path().join("file"));
    std::fs::write(&file, "old").unwrap();
    std::fs::write(&part, "new").unwrap();
    // Others may read, but not replace it, as with Word
    let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(&file).unwrap();
    let was = changed(&file).await;
    assert!(put_in_place(&part, &file, was).await.is_err());
    std::fs::write(&part, "old").unwrap();
    assert_eq!(put_in_place(&part, &file, was).await.unwrap(), was);
    drop(held);
}
