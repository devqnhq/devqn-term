//! Tells when Windows locks the screen, so that passwords do not stay open on a computer nobody sits at.
use std::sync::OnceLock;
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    System::RemoteDesktop::{NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification},
    UI::{
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::{WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK},
    },
};

static LOCKED: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

/// Calls `f` each time the screen is locked, on the thread of `window`. Call it once, on that thread.
pub fn watch(window: isize, f: impl Fn() + Send + Sync + 'static) -> windows::core::Result<()> {
    let _ = LOCKED.set(Box::new(f));
    let window = HWND(window as _);
    // SAFETY: `each` has the type Windows expects and lives as long as the program. Both end with the window
    unsafe {
        SetWindowSubclass(window, Some(each), 1, 0).ok()?;
        WTSRegisterSessionNotification(window, NOTIFY_FOR_THIS_SESSION)
    }
}

unsafe extern "system" fn each(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    if m == WM_WTSSESSION_CHANGE
        && w.0 as u32 == WTS_SESSION_LOCK
        && let Some(f) = LOCKED.get()
    {
        f()
    }
    // SAFETY: passes on what Windows gave
    unsafe { DefSubclassProc(h, m, w, l) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use windows::{
        Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, SendMessageW, WINDOW_EX_STYLE, WINDOW_STYLE, WTS_SESSION_UNLOCK,
        },
        core::w,
    };

    #[test]
    fn only_locking_the_screen_calls_back() {
        static N: AtomicUsize = AtomicUsize::new(0);
        // SAFETY: a hidden window of this thread, destroyed at the end
        unsafe {
            let h = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!(""),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            watch(h.0 as isize, || {
                N.fetch_add(1, Ordering::Relaxed);
            })
            .unwrap();
            for what in [WTS_SESSION_UNLOCK, WTS_SESSION_LOCK, WTS_SESSION_UNLOCK] {
                SendMessageW(h, WM_WTSSESSION_CHANGE, Some(WPARAM(what as usize)), None);
            }
            DestroyWindow(h).unwrap();
        }
        assert_eq!(N.load(Ordering::Relaxed), 1);
    }
}
