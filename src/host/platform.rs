//! Native windows, notification icon, startup registration and instance signals.
use anyhow::{ensure, Result};
use std::{
    cell::RefCell,
    collections::VecDeque,
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    path::PathBuf,
    ptr::{null, null_mut},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        System::{LibraryLoader::GetModuleHandleW, Threading::*},
        UI::{Controls::Dialogs::*, HiDpi::*, Shell::*, WindowsAndMessaging::*},
    },
};
use winreg::{enums::HKEY_CURRENT_USER, RegKey};

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn alert(s: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(s).as_ptr(),
            w!("Minazuki"),
            MB_OK | MB_ICONWARNING,
        );
    }
}
pub fn confirm_web(hwnd: HWND, name: &str) -> bool {
    let prompt=wide(&format!("Allow this web wallpaper to run JavaScript in the preview and on your desktop?\n\n{name}\n\nMinazuki cannot verify who made it. Choose No unless you trust the source."));
    unsafe {
        MessageBoxW(
            hwnd,
            prompt.as_ptr(),
            w!("Trust this web wallpaper?"),
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
        ) == IDYES
    }
}
pub fn confirm(hwnd: HWND, name: &str) -> bool {
    let prompt=wide(&format!("Remove “{name}” from Minazuki? Your original file stays in place. Any mode using this copy will switch back to Minazuki."));
    unsafe {
        MessageBoxW(
            hwnd,
            prompt.as_ptr(),
            w!("Remove wallpaper"),
            MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
        ) == IDYES
    }
}
const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub fn startup() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(KEY)
        .and_then(|k| k.get_raw_value("Minazuki"))
        .is_ok()
}
pub fn set_startup(enabled: bool) -> Result<()> {
    let (k, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(KEY)?;
    if enabled {
        k.set_value(
            "Minazuki",
            &format!("\"{}\" --startup", std::env::current_exe()?.display()),
        )?
    } else if startup() {
        k.delete_value("Minazuki")?
    }
    Ok(())
}
pub fn choose(hwnd: HWND) -> Result<Vec<PathBuf>> {
    let mut buffer = vec![0u16; 65536];
    let filter=wide("Live wallpapers\0*.mp4;*.m4v;*.webm;*.gif;*.webp;*.apng;*.png;*.jpg;*.jpeg;*.zip;*.html;*.htm;*.web\0Videos\0*.mp4;*.m4v;*.webm\0Images and animations\0*.gif;*.webp;*.apng;*.png;*.jpg;*.jpeg\0Web projects and ZIPs\0*.zip;*.web;*.html;*.htm\0");
    let mut dialog = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as _,
        hwndOwner: hwnd,
        lpstrFilter: filter.as_ptr(),
        nFilterIndex: 1,
        lpstrFile: buffer.as_mut_ptr(),
        nMaxFile: buffer.len() as _,
        lpstrTitle: w!("Add live wallpapers"),
        Flags: OFN_NOCHANGEDIR
            | OFN_FILEMUSTEXIST
            | OFN_EXPLORER
            | OFN_ALLOWMULTISELECT
            | OFN_HIDEREADONLY,
        ..Default::default()
    };
    if unsafe { GetOpenFileNameW(&mut dialog) } == 0 {
        ensure!(
            unsafe { CommDlgExtendedError() } == 0,
            "File selection failed. Try selecting fewer files."
        );
        return Ok(vec![]);
    }
    let mut parts = buffer
        .split(|v| *v == 0)
        .take_while(|s| !s.is_empty())
        .map(|s| PathBuf::from(OsString::from_wide(s)));
    let first = parts.next().unwrap_or_default();
    let mut paths: Vec<_> = parts.map(|p| first.join(p)).collect();
    if paths.is_empty() {
        paths.push(first)
    }
    Ok(paths)
}

pub struct Instance {
    open: HANDLE,
    exit: HANDLE,
    mutex: HANDLE,
}
impl Instance {
    pub fn claim(quiet: bool) -> Result<Option<Self>> {
        unsafe {
            let end = std::env::args_os().any(|a| a == "--exit");
            let open = CreateEventW(null(), 0, 0, w!("Local\\Minazuki.T4X.96F712A2.Open"));
            let exit = CreateEventW(null(), 0, 0, w!("Local\\Minazuki.T4X.96F712A2.Exit"));
            let mutex = CreateMutexW(null(), 1, w!("Local\\Minazuki.T4X.96F712A2"));
            let exists = GetLastError() == ERROR_ALREADY_EXISTS;
            ensure!(
                !mutex.is_null() && !open.is_null() && !exit.is_null(),
                "Could not open Minazuki’s startup signals."
            );
            if exists {
                if end {
                    SetEvent(exit);
                    ensure!(
                        matches!(
                            WaitForSingleObject(mutex, 7500),
                            WAIT_OBJECT_0 | WAIT_ABANDONED
                        ),
                        "Minazuki is still busy."
                    )
                } else if !quiet {
                    SetEvent(open);
                }
            }
            if exists || end {
                return Ok(None);
            }
            Ok(Some(Self { open, exit, mutex }))
        }
    }
    pub fn stop(&self) -> bool {
        unsafe { WaitForSingleObject(self.exit, 0) == WAIT_OBJECT_0 }
    }
    pub fn show(&self) -> bool {
        unsafe { WaitForSingleObject(self.open, 0) == WAIT_OBJECT_0 }
    }
}
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            ReleaseMutex(self.mutex);
            for h in [self.open, self.exit, self.mutex] {
                CloseHandle(h);
            }
        }
    }
}

pub enum Event {
    Close(HWND),
    Resize(HWND),
    Open,
    Menu,
    Explorer,
    Tick(usize),
    Mouse(Option<bool>, i32),
    End,
}
const TRAY: u32 = WM_APP + 3;
thread_local! {
 static EVENTS:RefCell<VecDeque<Event>>=const{RefCell::new(VecDeque::new())};
 static TASKBAR:u32=unsafe{RegisterWindowMessageW(w!("TaskbarCreated"))};
}
pub fn enqueue(e: Event) {
    EVENTS.with_borrow_mut(|q| q.push_back(e))
}
pub fn next() -> Option<Event> {
    EVENTS.with_borrow_mut(VecDeque::pop_front)
}
// No borrow of application state survives a reentrant Win32 or WebView2 call.
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_CLOSE => {
            enqueue(Event::Close(hwnd));
            return 0;
        }
        WM_ENDSESSION if wp != 0 => enqueue(Event::End),
        WM_SIZE | WM_MOVE => enqueue(Event::Resize(hwnd)),
        WM_TIMER => enqueue(Event::Tick(wp)),
        WM_DPICHANGED => {
            let r = &*(lp as *const RECT);
            SetWindowPos(
                hwnd,
                null_mut(),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            return 0;
        }
        WM_GETMINMAXINFO => {
            let m = &mut *(lp as *mut MINMAXINFO);
            let dpi = GetDpiForWindow(hwnd).max(96) as i32;
            m.ptMinTrackSize.x = (620 * dpi / 96).min(GetSystemMetrics(SM_CXSCREEN));
            m.ptMinTrackSize.y = (475 * dpi / 96).min(GetSystemMetrics(SM_CYSCREEN));
            return 0;
        }
        WM_INPUT => super::desktop::raw(lp),
        WM_NCHITTEST if GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_CHILD != 0 => {
            return HTTRANSPARENT as isize
        }
        TRAY => match lp as u32 {
            WM_LBUTTONUP => enqueue(Event::Open),
            WM_RBUTTONUP | WM_CONTEXTMENU => enqueue(Event::Menu),
            _ => {}
        },
        _ if msg != 0 && TASKBAR.with(|t| *t == msg) => enqueue(Event::Explorer),
        _ => (),
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}
const CLASS: *const u16 = w!("Minazuki.Rust.2");
fn icon() -> HICON {
    unsafe { LoadIconW(GetModuleHandleW(null()), 101usize as *const u16) }
}
pub struct Window(pub HWND);
impl Window {
    pub fn create(parent: HWND, style: u32, ext: u32, title: &str) -> Result<Self> {
        unsafe {
            let hwnd = CreateWindowExW(
                ext,
                CLASS,
                wide(title).as_ptr(),
                style,
                0,
                0,
                1,
                1,
                parent,
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            ensure!(
                !hwnd.is_null(),
                "Could not create a window. {}",
                std::io::Error::last_os_error()
            );
            Ok(Self(hwnd))
        }
    }
    pub fn settings() -> Result<Self> {
        unsafe {
            let win = Self::create(
                null_mut(),
                WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
                0,
                "Minazuki  ·  Wallpaper settings",
            )?;
            let dpi = GetDpiForWindow(win.0).max(96) as i32;
            let mut work = RECT::default();
            if SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut work as *mut RECT).cast(), 0) == 0 {
                work.right = GetSystemMetrics(SM_CXSCREEN);
                work.bottom = GetSystemMetrics(SM_CYSCREEN)
            }
            let (width, height) = (work.right - work.left, work.bottom - work.top);
            let w = (1040 * dpi / 96).min(width - 32);
            let h = (815 * dpi / 96).min(height - 32);
            SetWindowPos(
                win.0,
                null_mut(),
                work.left + (width - w) / 2,
                work.top + (height - h) / 2,
                w,
                h,
                SWP_NOZORDER,
            );
            win.show();
            Ok(win)
        }
    }
    pub fn show(&self) {
        unsafe {
            ShowWindow(
                self.0,
                if IsIconic(self.0) != 0 {
                    SW_RESTORE
                } else {
                    SW_SHOW
                },
            );
            SetForegroundWindow(self.0);
        }
    }
    pub fn visible(&self) -> bool {
        unsafe { IsWindowVisible(self.0) != 0 && IsIconic(self.0) == 0 }
    }
    pub fn timer(&self, id: usize, ms: u32) {
        unsafe {
            if ms == 0 {
                KillTimer(self.0, id);
            } else {
                SetTimer(self.0, id, ms, None);
            }
        }
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
        }
    }
}
pub struct Tray {
    pub window: Window,
    tip: String,
    registered: bool,
}
impl Tray {
    pub fn new() -> Result<Self> {
        unsafe {
            let wc = WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: GetModuleHandleW(null()),
                lpszClassName: CLASS,
                hIcon: icon(),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                ..Default::default()
            };
            ensure!(
                RegisterClassW(&wc) != 0,
                "Could not register the Minazuki window."
            );
            let window = Window::create(null_mut(), WS_POPUP, WS_EX_TOOLWINDOW, "Minazuki")?;
            window.timer(1, 100);
            let mut tray = Self {
                window,
                tip: String::new(),
                registered: false,
            };
            tray.update("Minazuki".into());
            Ok(tray)
        }
    }
    pub fn reset(&mut self) {
        self.registered = false
    }
    fn data(&self) -> NOTIFYICONDATAW {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as _,
            hWnd: self.window.0,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            hIcon: icon(),
            uCallbackMessage: TRAY,
            ..Default::default()
        };
        for (p, c) in data.szTip.iter_mut().take(126).zip(self.tip.encode_utf16()) {
            *p = c
        }
        data
    }
    pub fn update(&mut self, tip: String) {
        if self.registered && tip == self.tip {
            return;
        }
        self.tip = tip;
        self.registered = unsafe {
            Shell_NotifyIconW(
                if self.registered { NIM_MODIFY } else { NIM_ADD },
                &self.data(),
            ) != 0
        }
    }
    pub fn menu(&self, label: &str, paused: bool) -> i32 {
        unsafe {
            let hwnd = self.window.0;
            let menu = CreatePopupMenu();
            let mut pos = POINT::default();
            GetCursorPos(&mut pos);
            AppendMenuW(
                menu,
                MF_DISABLED | MF_GRAYED,
                0,
                wide(&label.replace('&', "&&")).as_ptr(),
            );
            AppendMenuW(menu, MF_STRING, 1, w!("Wallpaper settings"));
            AppendMenuW(
                menu,
                MF_STRING,
                2,
                if paused {
                    w!("Resume wallpaper")
                } else {
                    w!("Pause wallpaper")
                },
            );
            AppendMenuW(menu, MF_STRING, 3, w!("Restart wallpaper"));
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(menu, MF_STRING, 4, w!("Exit Minazuki"));
            SetForegroundWindow(hwnd);
            let choice = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                pos.x,
                pos.y,
                0,
                hwnd,
                null(),
            );
            DestroyMenu(menu);
            PostMessageW(hwnd, WM_NULL, 0, 0);
            choice
        }
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &self.data());
        }
    }
}
