use super::platform::{enqueue, Event, Window};
use minazuki::mouse::Route;
use std::ptr::{null, null_mut};
use windows::{
    core::Interface,
    Win32::UI::Accessibility::{AccessibleObjectFromWindow, IAccessible},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::ScreenToClient,
        UI::{
            HiDpi::GetDpiForWindow,
            Input::{KeyboardAndMouse::*, *},
            WindowsAndMessaging::*,
        },
    },
};

pub struct Desktop {
    pub window: Window,
    parent: HWND,
    shell: HWND,
    icons: HWND,
    bounds: [i32; 4],
    pub route: Route,
    target: String,
    last: Option<(i32, i32, bool)>,
}
unsafe fn child(parent: HWND, class: *const u16) -> HWND {
    FindWindowExW(parent, null_mut(), class, null())
}
impl Desktop {
    // Keep renderer tests entirely inside their own window, away from Explorer.
    #[cfg(test)]
    pub fn test_child(parent: HWND, window: Window) -> Self {
        Self {
            window,
            parent,
            shell: parent,
            icons: null_mut(),
            bounds: [0; 4],
            route: Route::default(),
            target: String::new(),
            last: None,
        }
    }
    pub fn attach(worker: bool) -> Option<Self> {
        unsafe {
            let root = FindWindowW(w!("Progman"), null());
            if root.is_null() {
                return None;
            }
            SendMessageTimeoutW(root, 0x052c, 13, 1, SMTO_ABORTIFHUNG, 700, null_mut());
            let mut shell = child(root, w!("SHELLDLL_DefView"));
            let wall = child(root, w!("WorkerW"));
            let raised = !shell.is_null()
                && (GetWindowLongW(root, GWL_EXSTYLE) as u32 & WS_EX_NOREDIRECTIONBITMAP != 0
                    || !wall.is_null());
            let (parent, icons) = if raised {
                if worker && !wall.is_null() {
                    (wall, null_mut())
                } else {
                    (root, shell)
                }
            } else {
                let mut target = root;
                if shell.is_null() {
                    target = null_mut();
                    loop {
                        target = FindWindowExW(null_mut(), target, w!("WorkerW"), null());
                        if target.is_null() {
                            return None;
                        }
                        shell = child(target, w!("SHELLDLL_DefView"));
                        if !shell.is_null() {
                            break;
                        }
                    }
                }
                let behind = FindWindowExW(null_mut(), target, w!("WorkerW"), null());
                if behind.is_null() || !child(behind, w!("SHELLDLL_DefView")).is_null() {
                    return None;
                }
                (behind, null_mut())
            };
            let ext = WS_EX_NOACTIVATE | if raised { WS_EX_LAYERED } else { 0 };
            let window = Window::create(
                parent,
                WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                ext,
                "",
            )
            .ok()?;
            if GetAncestor(window.0, GA_PARENT) != parent
                || raised && SetLayeredWindowAttributes(window.0, 0, 255, LWA_ALPHA) == 0
            {
                return None;
            }
            let mut host = Self {
                window,
                parent,
                shell,
                icons,
                bounds: [0; 4],
                route: Route::default(),
                target: String::new(),
                last: None,
            };
            host.place().then_some(host)
        }
    }
    pub fn layout(&self) -> &'static str {
        if self.icons.is_null() {
            "WorkerW"
        } else {
            "Raised desktop"
        }
    }
    pub fn place(&mut self) -> bool {
        unsafe {
            let hwnd = self.window.0;
            let mut p = POINT::default();
            if IsWindow(hwnd) == 0
                || IsWindow(self.shell) == 0
                || IsWindow(self.parent) == 0
                || ScreenToClient(self.parent, &mut p) == 0
            {
                return false;
            }
            let w = GetSystemMetrics(SM_CXSCREEN);
            let h = GetSystemMetrics(SM_CYSCREEN);
            let bounds = [p.x, p.y, w, h];
            if self.bounds != bounds
                || !self.icons.is_null() && GetWindow(hwnd, GW_HWNDPREV) != self.icons
            {
                if SetWindowPos(
                    hwnd,
                    self.icons,
                    p.x,
                    p.y,
                    w,
                    h,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                ) == 0
                {
                    return false;
                }
                self.bounds = bounds;
            }
            true
        }
    }
    pub fn target(&mut self, id: &str, manager: &Window) {
        if self.target == id {
            return;
        }
        self.route.reset(primary());
        self.last = None;
        let on = !id.is_empty();
        self.target = id.into();
        let device = RAWINPUTDEVICE {
            usUsagePage: 1,
            usUsage: 2,
            dwFlags: if on { RIDEV_INPUTSINK } else { RIDEV_REMOVE },
            hwndTarget: if on { manager.0 } else { null_mut() },
        };
        unsafe {
            RegisterRawInputDevices(&device, 1, size_of::<RAWINPUTDEVICE>() as u32);
        }
        manager.timer(2, if on { 16 } else { 0 });
    }
    pub fn sample(&mut self, down: Option<bool>, wheel: i32) {
        unsafe {
            if self.target.is_empty() {
                return;
            }
            let down = down.unwrap_or_else(primary);
            let mut p = POINT::default();
            if GetCursorPos(&mut p) == 0 {
                self.last = None;
                self.route.sample(false, down, 0, 0, 1., 0);
                return;
            }
            let sample = (p.x, p.y, down);
            if self.last == Some(sample) && wheel == 0 {
                return;
            }
            let edge = self.last.is_none_or(|t| t.2 != down);
            self.last = Some(sample);
            let mut local = p;
            let hwnd = self.window.0;
            let mut over = ScreenToClient(hwnd, &mut local) != 0
                && (0..self.bounds[2]).contains(&local.x)
                && (0..self.bounds[3]).contains(&local.y);
            if over {
                let hit = WindowFromPoint(p);
                let list = child(self.shell, w!("SysListView32"));
                over = !hit.is_null()
                    && IsWindow(self.shell) != 0
                    && (hit == self.shell
                        || hit == self.parent
                        || hit == GetAncestor(self.shell, GA_PARENT)
                        || hit == list && (!edge && wheel == 0 || empty_space(list, p)));
            }
            self.route.sample(
                over,
                down,
                local.x,
                local.y,
                GetDpiForWindow(hwnd).max(96) as f64 / 96.,
                wheel,
            )
        }
    }
}
unsafe fn empty_space(list: HWND, p: POINT) -> bool {
    let mut ptr = null_mut();
    if AccessibleObjectFromWindow(
        windows::Win32::Foundation::HWND(list),
        0xfffffffc,
        &IAccessible::IID,
        &mut ptr,
    )
    .is_err()
        || ptr.is_null()
    {
        return false;
    }
    let obj = IAccessible::from_raw(ptr);
    obj.accHitTest(p.x, p.y)
        .ok()
        .and_then(|v| i32::try_from(&v).ok())
        == Some(0)
}
fn primary() -> bool {
    unsafe {
        GetAsyncKeyState(if GetSystemMetrics(SM_SWAPBUTTON) != 0 {
            VK_RBUTTON
        } else {
            VK_LBUTTON
        } as i32)
            < 0
    }
}
pub unsafe fn raw(lp: isize) {
    let mut data = RAWINPUT::default();
    let mut n = size_of::<RAWINPUT>() as u32;
    if GetRawInputData(
        lp as _,
        RID_INPUT,
        (&mut data as *mut RAWINPUT).cast(),
        &mut n,
        size_of::<RAWINPUTHEADER>() as _,
    ) != size_of::<RAWINPUT>() as u32
        || data.header.dwType != RIM_TYPEMOUSE
    {
        return;
    }
    let buttons = data.data.mouse.Anonymous.Anonymous;
    let first = if GetSystemMetrics(SM_SWAPBUTTON) != 0 {
        4
    } else {
        1
    };
    if buttons.usButtonFlags & first != 0 {
        enqueue(Event::Mouse(Some(true), 0))
    }
    if buttons.usButtonFlags & (first << 1) != 0 {
        enqueue(Event::Mouse(Some(false), 0))
    }
    if buttons.usButtonFlags & 0x0400 != 0 {
        enqueue(Event::Mouse(None, -(buttons.usButtonData as i16 as i32)))
    }
}
pub fn fullscreen() -> bool {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() || IsWindowVisible(hwnd) == 0 {
            return false;
        }
        let mut name = [0; 128];
        let n = GetClassNameW(hwnd, name.as_mut_ptr(), 128);
        if matches!(
            String::from_utf16_lossy(&name[..n as usize]).as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return false;
        }
        let mut r = RECT::default();
        GetWindowRect(hwnd, &mut r) != 0
            && r.left <= 0
            && r.top <= 0
            && r.right >= GetSystemMetrics(SM_CXSCREEN)
            && r.bottom >= GetSystemMetrics(SM_CYSCREEN)
    }
}
