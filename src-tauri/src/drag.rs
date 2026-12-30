//! Files dragged out of the window, to Explorer or to another program. Windows only.
//!
//! Files of this computer are offered as paths. Those of a server have none: the program they are dropped on asks for a
//! list, and then for the content of one after the other, which comes from the server at that moment. Only copying is
//! offered, so nothing can disappear here.
use crate::{
    files::{self, Entry, Fs, Progress},
    transfer::{Pick, Queue, numbered},
};
use anyhow::{Context, Result, anyhow, bail};
use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::{HashSet, VecDeque},
    ffi::c_void,
    mem::ManuallyDrop,
    rc::Rc,
    sync::Arc,
    time::Duration,
};
use tauri::{AppHandle, Emitter};
use tokio::{
    io::{AsyncReadExt, DuplexStream},
    runtime::Handle,
    sync::oneshot,
    task::JoinHandle,
    time::{Instant, timeout_at},
};
use tokio_util::sync::{CancellationToken, DropGuard};
use windows::{
    Win32::{
        Foundation::*,
        Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL},
        System::{
            Com::*,
            DataExchange::RegisterClipboardFormatW,
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
            Ole::*,
            SystemServices::{MK_LBUTTON, MK_RBUTTON, MODIFIERKEYS_FLAGS},
            Threading::{AttachThreadInput, GetCurrentThreadId},
        },
        UI::{
            Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON},
            Shell::*,
            WindowsAndMessaging::*,
        },
    },
    core::{BOOL, HRESULT, Ref, implement},
};

/// "Not yet, ask again". The bindings keep it with the ones for Internet Explorer.
const E_PENDING: HRESULT = HRESULT(0x8000000A_u32 as i32);

/// A file or folder below what is dragged.
#[derive(Clone, Debug)]
struct Found {
    /// Where it goes below the folder it is dropped on, such as `docs\a.txt`.
    to: String,
    path: String,
    dir: bool,
    size: u64,
    modified: u64,
}

/// Everything below the picked files and folders, each folder before what is in it. Like the queue, it leaves out links
/// inside of folders, because they can lead in a circle.
async fn walk(fs: &Fs, picks: &[Pick], stop: &CancellationToken) -> Result<Vec<Found>> {
    let mut todo = VecDeque::new();
    for p in picks {
        let (mut dir, mut size, mut modified) = (p.dir, 0, 0);
        if !dir {
            let s = fs.stat(&p.path).await?.ok_or_else(|| anyhow!(t!("{0} no longer exists.", p.path)))?;
            (dir, size, modified) = (s.dir, s.size, s.modified)
        }
        todo.push_back((String::new(), p.name.clone(), p.path.clone(), dir, size, modified))
    }
    let (mut all, mut taken) = (vec![], HashSet::new());
    while let Some((into, name, path, dir, size, modified)) = todo.pop_front() {
        // Only between two folders: a request cut short would spoil a connection that the panel shares
        if stop.is_cancelled() {
            bail!(t!("Stopped."))
        }
        let name = files::safe_name(&name);
        let mut to = format!("{into}{name}");
        let mut n = 1;
        // "A" and "a" are two files on a server, but one here
        while !taken.insert(to.to_lowercase()) {
            to = format!("{into}{}", numbered(&name, n));
            n += 1
        }
        // The room Windows has for it, with a zero at the end
        if to.encode_utf16().count() > 259 {
            bail!(t!("This path is too long for Windows: {0}", to))
        }
        if dir {
            for e in fs.list_all(&path).await?.into_iter().rev().filter(|e| !e.link) {
                let Entry { name, path, dir, size, modified, .. } = e;
                todo.push_front((format!("{to}\\"), name, path, dir, size, modified))
            }
        }
        all.push(Found { to, path, dir, size, modified })
    }
    Ok(all)
}

/// The list on its way from the server.
struct Listing {
    task: JoinHandle<Result<(Fs, Vec<Found>)>>,
    /// How long a program that is only passed over may wait for it.
    patience: Instant,
    /// Stops it when nobody wants it any more.
    _stop: DropGuard,
}

/// What is dragged. The program it was dropped on can hold it longer than the drag lasts.
struct Source {
    queue: Arc<Queue>,
    tab: String,
    picks: Vec<Pick>,
    rt: Handle,
    /// A connection of its own over FTP, so the panel keeps working.
    fs: OnceCell<Fs>,
    list: OnceCell<Vec<Found>>,
    listing: RefCell<Option<Listing>>,
    /// The button is still down. Our window shares its input with this thread, so nothing here may take long.
    hovering: Cell<bool>,
    /// The other program copies in the background, after the drag.
    copying: Cell<bool>,
    /// What failed, and why. A file that arrives when asked for again is taken off.
    errors: RefCell<Vec<(String, String)>>,
    done: RefCell<Option<oneshot::Sender<Result<()>>>>,
}
impl Source {
    fn list(&self) -> std::result::Result<&[Found], HRESULT> {
        if self.list.get().is_none() {
            let mut listing = self.listing.borrow_mut();
            let l = listing.get_or_insert_with(|| self.ask());
            let r = self.rt.block_on(async {
                if self.hovering.get() {
                    timeout_at(l.patience, &mut l.task).await.ok()
                } else {
                    Some((&mut l.task).await)
                }
            });
            let Some(r) = r else { return Err(E_PENDING) };
            *listing = None;
            let (fs, list) =
                r.map_err(anyhow::Error::from).and_then(|r| r).map_err(|e| self.failed(String::new(), e))?;
            self.arrived("");
            let _ = (self.fs.set(fs), self.list.set(list));
        }
        self.list.get().map(Vec::as_slice).ok_or(E_UNEXPECTED)
    }
    fn ask(&self) -> Listing {
        let (queue, tab, picks) = (self.queue.clone(), self.tab.clone(), self.picks.clone());
        let stop = CancellationToken::new();
        let s = stop.clone();
        let task = self.rt.spawn(async move {
            let fs = queue.worker(&tab).await?;
            let list = walk(&fs, &picks, &s).await?;
            Ok((fs, list))
        });
        Listing { task, patience: Instant::now() + Duration::from_millis(300), _stop: stop.drop_guard() }
    }
    /// Windows only gets a number. The reason is told in our own window.
    fn failed(&self, what: String, e: anyhow::Error) -> HRESULT {
        let mut errors = self.errors.borrow_mut();
        if errors.iter().all(|(w, _)| *w != what) {
            errors.push((what, format!("{e:#}")))
        }
        STG_E_READFAULT
    }
    fn arrived(&self, what: &str) {
        self.errors.borrow_mut().retain(|(w, _)| w != what)
    }
    fn finish(&self) {
        if let Some(done) = self.done.take() {
            let _ = done.send(self.errors.take().into_iter().next().map_or(Ok(()), |(_, e)| Err(anyhow!(e))));
        }
    }
}
impl Drop for Source {
    fn drop(&mut self) {
        self.finish();
        // Ends the thread, see `out`
        unsafe { PostQuitMessage(0) }
    }
}

/// Memory that belongs to whoever gets it.
pub fn block(bytes: &[u8]) -> windows::core::Result<HGLOBAL> {
    // SAFETY: the block is as large as what is copied into it
    unsafe {
        let block = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
        GlobalLock(block).cast::<u8>().copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
        let _ = GlobalUnlock(block);
        Ok(block)
    }
}
/// Paths of this computer, the way Explorer offers them.
pub fn paths<'a>(paths: impl Iterator<Item = &'a std::path::Path>) -> windows::core::Result<HGLOBAL> {
    use std::os::windows::ffi::OsStrExt;
    let head = DROPFILES { pFiles: size_of::<DROPFILES>() as u32, fWide: true.into(), ..Default::default() };
    // SAFETY: plain numbers without gaps
    let mut all =
        unsafe { std::slice::from_raw_parts((&raw const head).cast::<u8>(), size_of::<DROPFILES>()) }.to_vec();
    for p in paths {
        all.extend(p.as_os_str().encode_wide().chain([0]).flat_map(u16::to_le_bytes))
    }
    all.extend([0, 0]);
    block(&all)
}

fn descriptor(f: &Found, keep_time: bool) -> FILEDESCRIPTORW {
    let mut d =
        FILEDESCRIPTORW { dwFlags: (FD_ATTRIBUTES.0 | FD_PROGRESSUI.0 | FD_UNICODE.0) as u32, ..Default::default() };
    if f.dir {
        d.dwFileAttributes = FILE_ATTRIBUTE_DIRECTORY.0
    } else {
        d.dwFileAttributes = FILE_ATTRIBUTE_NORMAL.0;
        d.dwFlags |= FD_FILESIZE.0 as u32;
        (d.nFileSizeHigh, d.nFileSizeLow) = ((f.size >> 32) as u32, f.size as u32);
        if keep_time && f.modified > 0 {
            // Windows counts in 100 ns since 1601
            let t = (f.modified + 11_644_473_600).saturating_mul(10_000_000);
            d.dwFlags |= FD_WRITESTIME.0 as u32;
            d.ftLastWriteTime = FILETIME { dwHighDateTime: (t >> 32) as u32, dwLowDateTime: t as u32 }
        }
    }
    let mut name = [0; 260];
    for (to, c) in name.iter_mut().take(259).zip(f.to.encode_utf16()) {
        *to = c
    }
    d.cFileName = name;
    d
}

/// The formats of files that have no path.
fn formats() -> (u16, u16) {
    // SAFETY: the names are constants
    unsafe {
        (RegisterClipboardFormatW(CFSTR_FILEDESCRIPTORW) as u16, RegisterClipboardFormatW(CFSTR_FILECONTENTS) as u16)
    }
}
fn format(id: u16, tymed: TYMED) -> FORMATETC {
    FORMATETC { cfFormat: id, dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: tymed.0 as u32, ..Default::default() }
}

// Not agile: every call comes to the thread of the drag, so nothing here needs a lock
#[implement(IDataObject, IDataObjectAsyncCapability, Agile = false)]
struct Data(Rc<Source>);
impl Data {
    fn offers(&self) -> Vec<FORMATETC> {
        if self.0.tab.is_empty() {
            return vec![format(CF_HDROP.0, TYMED_HGLOBAL)];
        }
        let (list, content) = formats();
        vec![format(list, TYMED_HGLOBAL), format(content, TYMED_ISTREAM)]
    }
    fn has(&self, f: &FORMATETC) -> bool {
        self.offers()
            .iter()
            .any(|o| o.cfFormat == f.cfFormat && o.tymed & f.tymed != 0 && f.dwAspect == DVASPECT_CONTENT.0)
    }
}
#[allow(non_snake_case)]
impl IDataObject_Impl for Data_Impl {
    fn GetData(&self, f: *const FORMATETC) -> windows::core::Result<STGMEDIUM> {
        // SAFETY: Windows passes a valid pointer or none
        let f = unsafe { f.as_ref() }.ok_or(E_POINTER)?;
        if !self.has(f) {
            return Err(DV_E_FORMATETC.into());
        }
        let memory =
            |hGlobal| STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal }, ..Default::default() };
        if self.0.tab.is_empty() {
            return paths(self.0.picks.iter().map(|p| p.path.as_ref())).map(memory);
        }
        let list = self.0.list()?;
        if f.cfFormat == formats().0 {
            let keep_time = self.0.queue.keeps_time();
            let mut all = (list.len() as u32).to_le_bytes().to_vec();
            for d in list.iter().map(|x| descriptor(x, keep_time)) {
                // SAFETY: a packed structure of plain numbers
                all.extend(unsafe {
                    std::slice::from_raw_parts((&raw const d).cast::<u8>(), size_of::<FILEDESCRIPTORW>())
                })
            }
            return block(&all).map(memory);
        }
        let file = usize::try_from(f.lindex).ok().and_then(|i| list.get(i)).filter(|x| !x.dir).ok_or(DV_E_LINDEX)?;
        let stream: IStream =
            Content { source: self.0.clone(), file: file.clone(), at: 0.into(), pipe: None.into() }.into();
        Ok(STGMEDIUM {
            tymed: TYMED_ISTREAM.0 as u32,
            u: STGMEDIUM_0 { pstm: ManuallyDrop::new(Some(stream)) },
            ..Default::default()
        })
    }
    fn GetDataHere(&self, _: *const FORMATETC, _: *mut STGMEDIUM) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn QueryGetData(&self, f: *const FORMATETC) -> HRESULT {
        // SAFETY: as above
        if unsafe { f.as_ref() }.is_some_and(|f| self.has(f)) { S_OK } else { DV_E_FORMATETC }
    }
    fn GetCanonicalFormatEtc(&self, _: *const FORMATETC, out: *mut FORMATETC) -> HRESULT {
        // SAFETY: as above
        if let Some(out) = unsafe { out.as_mut() } {
            out.ptd = std::ptr::null_mut()
        }
        E_NOTIMPL
    }
    fn SetData(&self, _: *const FORMATETC, _: *const STGMEDIUM, _: BOOL) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn EnumFormatEtc(&self, direction: u32) -> windows::core::Result<IEnumFORMATETC> {
        if direction != DATADIR_GET.0 as u32 {
            return Err(E_NOTIMPL.into());
        }
        // SAFETY: the list is copied
        unsafe { SHCreateStdEnumFmtEtc(&self.offers()) }
    }
    fn DAdvise(&self, _: *const FORMATETC, _: u32, _: Ref<IAdviseSink>) -> windows::core::Result<u32> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }
    fn DUnadvise(&self, _: u32) -> windows::core::Result<()> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }
    fn EnumDAdvise(&self) -> windows::core::Result<IEnumSTATDATA> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }
}
/// Lets Explorer copy in the background. Without it, its window would stand still until everything has arrived.
#[allow(non_snake_case)]
impl IDataObjectAsyncCapability_Impl for Data_Impl {
    fn SetAsyncMode(&self, _: BOOL) -> windows::core::Result<()> {
        Ok(())
    }
    fn GetAsyncMode(&self) -> windows::core::Result<BOOL> {
        Ok((!self.0.tab.is_empty()).into())
    }
    fn StartOperation(&self, _: Ref<IBindCtx>) -> windows::core::Result<()> {
        self.0.copying.set(true);
        Ok(())
    }
    fn InOperation(&self) -> windows::core::Result<BOOL> {
        Ok(self.0.copying.get().into())
    }
    fn EndOperation(&self, _: HRESULT, _: Ref<IBindCtx>, _: u32) -> windows::core::Result<()> {
        self.0.copying.set(false);
        self.0.finish();
        Ok(())
    }
}

/// The content of one file. Nothing is read from the server before the first byte is wanted.
#[implement(IStream, Agile = false)]
struct Content {
    source: Rc<Source>,
    file: Found,
    at: Cell<u64>,
    pipe: RefCell<Option<Pipe>>,
}
struct Pipe {
    out: DuplexStream,
    /// None once it has ended well.
    task: Option<JoinHandle<Result<()>>>,
    /// Stops reading when nobody wants the rest.
    _stop: DropGuard,
}
impl Content {
    fn open(&self) -> Result<Pipe> {
        let (mut into, out) = tokio::io::duplex(1024 * 1024);
        let stop = CancellationToken::new();
        let (fs, queue) = (self.source.fs.get().context("fs")?.clone(), self.source.queue.clone());
        let (path, at, s) = (self.file.path.clone(), self.at.get(), stop.clone());
        let task = self.source.rt.spawn(async move {
            let p = Progress { report: &|_| {}, stop: s.clone(), limit: Some(&queue.limit) };
            tokio::select! { r = fs.get(&path, at, &mut into, &p) => r, _ = s.cancelled() => bail!(t!("Stopped.")) }
        });
        Ok(Pipe { out, task: Some(task), _stop: stop.drop_guard() })
    }
    /// Fills `buf`. Less than that is the end of the file, so a broken connection must be an error and not a short answer.
    fn fill(&self, buf: &mut [u8]) -> Result<usize> {
        let mut pipe = self.pipe.borrow_mut();
        if pipe.is_none() {
            *pipe = Some(self.open()?)
        }
        let pipe = pipe.as_mut().context("pipe")?;
        self.source.rt.block_on(async {
            let mut n = 0;
            while n < buf.len() && pipe.task.is_some() {
                let more = pipe.out.read(&mut buf[n..]).await?;
                if more == 0 {
                    if let Some(task) = pipe.task.take() {
                        task.await??
                    }
                    let end = self.at.get() + n as u64;
                    if end < self.file.size {
                        bail!(t!("The copy is incomplete: {0} of {1} bytes.", end, self.file.size))
                    }
                }
                n += more
            }
            self.at.set(self.at.get() + n as u64);
            Ok(n)
        })
    }
}
#[allow(non_snake_case)]
impl ISequentialStream_Impl for Content_Impl {
    fn Read(&self, to: *mut c_void, len: u32, read: *mut u32) -> HRESULT {
        if to.is_null() {
            return STG_E_INVALIDPOINTER;
        }
        // SAFETY: the caller has room for `len` bytes. They are set first, because Rust must not see unset ones
        let buf = unsafe {
            to.cast::<u8>().write_bytes(0, len as usize);
            std::slice::from_raw_parts_mut(to.cast::<u8>(), len as usize)
        };
        let (n, code) = match self.fill(buf) {
            Ok(n) => {
                if self.at.get() >= self.file.size {
                    self.source.arrived(&self.file.to)
                }
                (n, if n == buf.len() { S_OK } else { S_FALSE })
            }
            Err(e) => {
                // Asked again, it starts over from the same place
                self.pipe.take();
                (0, self.source.failed(self.file.to.clone(), e.context(self.file.to.clone())))
            }
        };
        // SAFETY: valid, or null when the caller does not want to know
        if let Some(read) = unsafe { read.as_mut() } {
            *read = n as u32
        }
        code
    }
    fn Write(&self, _: *const c_void, _: u32, _: *mut u32) -> HRESULT {
        STG_E_ACCESSDENIED
    }
}
#[allow(non_snake_case)]
impl IStream_Impl for Content_Impl {
    fn Seek(&self, by: i64, from: STREAM_SEEK, now: *mut u64) -> windows::core::Result<()> {
        let base = match from {
            STREAM_SEEK_SET => 0,
            STREAM_SEEK_CUR => self.at.get(),
            STREAM_SEEK_END => self.file.size,
            _ => return Err(STG_E_INVALIDFUNCTION.into()),
        };
        let at = base.checked_add_signed(by).ok_or(STG_E_INVALIDFUNCTION)?;
        if at != self.at.replace(at) {
            self.pipe.take();
        }
        // SAFETY: valid, or null when the caller does not want to know
        if let Some(now) = unsafe { now.as_mut() } {
            *now = at
        }
        Ok(())
    }
    fn Stat(&self, out: *mut STATSTG, _: &STATFLAG) -> windows::core::Result<()> {
        // SAFETY: valid or null. The name is left out, which is allowed
        let out = unsafe { out.as_mut() }.ok_or(STG_E_INVALIDPOINTER)?;
        *out = STATSTG { r#type: STGTY_STREAM.0 as u32, cbSize: self.file.size, ..Default::default() };
        Ok(())
    }
    fn SetSize(&self, _: u64) -> windows::core::Result<()> {
        Err(STG_E_ACCESSDENIED.into())
    }
    fn CopyTo(&self, _: Ref<IStream>, _: u64, _: *mut u64, _: *mut u64) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn Commit(&self, _: &STGC) -> windows::core::Result<()> {
        Ok(())
    }
    fn Revert(&self) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn LockRegion(&self, _: u64, _: u64, _: &LOCKTYPE) -> windows::core::Result<()> {
        Err(STG_E_INVALIDFUNCTION.into())
    }
    fn UnlockRegion(&self, _: u64, _: u64, _: u32) -> windows::core::Result<()> {
        Err(STG_E_INVALIDFUNCTION.into())
    }
    fn Clone(&self) -> windows::core::Result<IStream> {
        Err(E_NOTIMPL.into())
    }
}

/// Our window, and the thread that has the mouse.
#[derive(Clone, Copy)]
struct Home {
    window: HWND,
    thread: u32,
}
impl Home {
    /// Whether the pointer is over our window, and no other one lies between.
    fn below_pointer(&self) -> bool {
        let mut at = POINT::default();
        // SAFETY: only asks
        unsafe { GetCursorPos(&mut at).is_ok() && GetAncestor(WindowFromPoint(at), GA_ROOT) == self.window }
    }
    /// The button went down in our window. Only a thread that shares its input may follow the mouse from there.
    fn share_input(&self, on: bool) {
        // SAFETY: both threads live. Separating them twice does nothing
        let _ = unsafe { AttachThreadInput(GetCurrentThreadId(), self.thread, on) };
    }
}

#[implement(IDropSource, Agile = false)]
struct Hand {
    home: Home,
    source: Rc<Source>,
    /// The pointer came back to our window, where the page takes over again.
    back: Rc<Cell<bool>>,
}
#[allow(non_snake_case)]
impl IDropSource_Impl for Hand_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        if escape.as_bool() || keys.contains(MK_RBUTTON) {
            return DRAGDROP_S_CANCEL;
        }
        if self.home.below_pointer() {
            self.back.set(true);
            return DRAGDROP_S_CANCEL;
        }
        if keys.contains(MK_LBUTTON) {
            return S_OK;
        }
        // Some programs fetch everything before the drop ends. Our window must not wait for that
        self.source.hovering.set(false);
        self.home.share_input(false);
        DRAGDROP_S_DROP
    }
    fn GiveFeedback(&self, _: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

fn held() -> bool {
    // SAFETY: only asks. The keys are those of the mouse itself, before left and right are swapped
    unsafe {
        let left = if GetSystemMetrics(SM_SWAPBUTTON) == 0 { VK_LBUTTON } else { VK_RBUTTON };
        GetAsyncKeyState(left.0.into()) < 0
    }
}

/// Called when the page starts to drag. Waits until the pointer leaves the window, and goes on from there. Returns when
/// everything has been copied, or the page has dealt with the files itself.
pub async fn out(app: AppHandle, window: isize, queue: Arc<Queue>, tab: String, picks: Vec<Pick>) -> Result<()> {
    let (done, end) = oneshot::channel();
    let rt = Handle::current();
    // A thread of its own: reading from a server would stop the window
    std::thread::spawn(move || {
        let window = HWND(window as _);
        // SAFETY: only asks
        let home = Home { window, thread: unsafe { GetWindowThreadProcessId(window, None) } };
        let source = Rc::new(Source {
            queue,
            tab,
            picks,
            rt,
            fs: Default::default(),
            list: Default::default(),
            listing: Default::default(),
            hovering: false.into(),
            copying: false.into(),
            errors: Default::default(),
            done: Some(done).into(),
        });
        // SAFETY: OLE is closed on the thread that opened it, after everything that uses it
        unsafe {
            if let Err(e) = OleInitialize(None) {
                let _ = source.failed(String::new(), e.into());
                return;
            }
            drag(&app, home, source);
            // The other program may still read. Dropping the last part of `Source` ends this
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).0 > 0 {
                DispatchMessageW(&m);
            }
            OleUninitialize()
        }
    });
    end.await?
}
fn drag(app: &AppHandle, home: Home, source: Rc<Source>) {
    let data: IDataObject = Data(source.clone()).into();
    loop {
        while held() && home.below_pointer() {
            std::thread::sleep(Duration::from_millis(15))
        }
        if !held() {
            break;
        }
        let _ = app.emit("dragged", "out");
        let back = Rc::new(Cell::new(false));
        let hand: IDropSource = Hand { home, source: source.clone(), back: back.clone() }.into();
        source.hovering.set(true);
        home.share_input(true);
        // SAFETY: both objects outlive the call
        let r = unsafe { DoDragDrop(&data, &hand, DROPEFFECT_COPY, &mut DROPEFFECT::default()) };
        source.hovering.set(false);
        home.share_input(false);
        if back.get() {
            let _ = app.emit("dragged", "back");
            continue;
        }
        let _ = app.emit("dragged", "end");
        if let Err(e) = r.ok() {
            let _ = source.failed(String::new(), e.into());
        }
        break;
    }
    if !source.copying.get() {
        source.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of this computer that plays a server.
    fn server(dir: &std::path::Path, names: &[&str], rt: &tokio::runtime::Runtime) -> Rc<Source> {
        let pick = |n: &&str| {
            let path = dir.join(n);
            Pick { dir: path.is_dir(), path: path.to_string_lossy().into(), name: n.to_string(), to: None }
        };
        Rc::new(Source {
            queue: Queue::new(Arc::new(|_| Box::pin(async { Some(Fs::Local) }))),
            tab: "far".into(),
            picks: names.iter().map(pick).collect(),
            rt: rt.handle().clone(),
            fs: Default::default(),
            list: Default::default(),
            listing: Default::default(),
            hovering: false.into(),
            copying: false.into(),
            errors: Default::default(),
            done: None.into(),
        })
    }
    fn read(data: &IDataObject, i: i32) -> std::result::Result<Vec<u8>, HRESULT> {
        let want = FORMATETC { lindex: i, ..format(formats().1, TYMED_ISTREAM) };
        unsafe {
            let m = data.GetData(&want).map_err(|e| e.code())?;
            let s = ManuallyDrop::into_inner(m.u.pstm).unwrap();
            let (mut all, mut buf) = (vec![], vec![1u8; 70_000]);
            loop {
                let mut n = 0;
                s.Read(buf.as_mut_ptr().cast(), buf.len() as u32, Some(&mut n)).ok().map_err(|e| e.code())?;
                all.extend(&buf[..n as usize]);
                if (n as usize) < buf.len() {
                    return Ok(all);
                }
            }
        }
    }

    #[test]
    fn folders_come_with_everything_in_them() {
        let (dir, rt) = (tempfile::tempdir().unwrap(), tokio::runtime::Runtime::new().unwrap());
        std::fs::create_dir_all(dir.path().join("docs/empty")).unwrap();
        let big: Vec<u8> = (0..3_000_000u32).map(|n| n as u8).collect();
        std::fs::write(dir.path().join("docs/tệp.bin"), &big).unwrap();
        std::fs::write(dir.path().join("zero"), "").unwrap();
        let source = server(dir.path(), &["docs", "zero"], &rt);
        let names: Vec<_> = source.list().unwrap().iter().map(|f| f.to.clone()).collect();
        assert_eq!(names, ["docs", "docs\\empty", "docs\\tệp.bin", "zero"]);
        let data: IDataObject = Data(source).into();
        assert!(read(&data, 2).unwrap() == big);
        assert!(read(&data, 3).unwrap().is_empty());
        assert!(read(&data, 0).is_err(), "a folder has no content");
        assert!(read(&data, 9).is_err());
        let m = unsafe { data.GetData(&format(formats().0, TYMED_HGLOBAL)) }.unwrap();
        unsafe {
            let p = GlobalLock(m.u.hGlobal).cast::<u8>();
            assert_eq!(p.cast::<u32>().read_unaligned(), 4);
            let d = p.add(4).cast::<FILEDESCRIPTORW>().add(2).read_unaligned();
            let name = d.cFileName;
            assert_eq!(String::from_utf16_lossy(&name).trim_end_matches('\0'), "docs\\tệp.bin");
            assert_eq!({ d.nFileSizeLow }, 3_000_000);
            let _ = GlobalUnlock(m.u.hGlobal);
            let _ = GlobalFree(Some(m.u.hGlobal));
        }
    }
    #[test]
    fn a_slow_server_does_not_hold_up_a_drag_that_only_passes_by() {
        let (dir, rt) = (tempfile::tempdir().unwrap(), tokio::runtime::Runtime::new().unwrap());
        std::fs::write(dir.path().join("a"), "0123456789").unwrap();
        let mut source = server(dir.path(), &["a"], &rt);
        Rc::get_mut(&mut source).unwrap().queue = Queue::new(Arc::new(|_| {
            Box::pin(async {
                tokio::time::sleep(Duration::from_secs(3)).await;
                Some(Fs::Local)
            })
        }));
        source.hovering.set(true);
        let data: IDataObject = Data(source.clone()).into();
        let start = Instant::now();
        for _ in 0..20 {
            assert_eq!(read(&data, 0), Err(E_PENDING));
        }
        assert!(start.elapsed() < Duration::from_secs(2), "it waits once, not every time");
        assert!(source.errors.borrow().is_empty());
        source.hovering.set(false);
        assert_eq!(read(&data, 0).unwrap(), b"0123456789");
    }
    #[test]
    fn a_file_that_ends_too_early_is_an_error() {
        let (dir, rt) = (tempfile::tempdir().unwrap(), tokio::runtime::Runtime::new().unwrap());
        let file = dir.path().join("a");
        std::fs::write(&file, "0123456789").unwrap();
        let source = server(dir.path(), &["a"], &rt);
        source.list().unwrap();
        std::fs::write(&file, "0123").unwrap();
        let data: IDataObject = Data(source.clone()).into();
        assert_eq!(read(&data, 0), Err(STG_E_READFAULT));
        assert_eq!(source.errors.borrow().len(), 1);
        std::fs::remove_file(&file).unwrap();
        assert_eq!(read(&data, 0), Err(STG_E_READFAULT));
        std::fs::write(&file, "0123456789").unwrap();
        assert_eq!(read(&data, 0).unwrap(), b"0123456789");
        assert!(source.errors.borrow().is_empty(), "it arrived in the end");
    }
    #[test]
    fn names_of_a_server_stay_apart_and_inside_the_folder() {
        let (dir, rt) = (tempfile::tempdir().unwrap(), tokio::runtime::Runtime::new().unwrap());
        let file = dir.path().join("a.txt");
        std::fs::write(&file, "").unwrap();
        let pick = |n: &str| Pick { path: file.to_string_lossy().into(), name: n.into(), dir: false, to: None };
        let all = rt
            .block_on(walk(&Fs::Local, &[pick("a.txt"), pick("A.txt"), pick("..\\..\\b")], &Default::default()))
            .unwrap();
        let names: Vec<_> = all.iter().map(|f| f.to.as_str()).collect();
        assert_eq!(names, ["a.txt", "A (1).txt", ".._.._b"]);
        assert!(rt.block_on(walk(&Fs::Local, &[pick(&"x".repeat(260))], &Default::default())).is_err());
    }
}
