use super::{
    Prefs,
    memory::{Meter, bytes},
};
use std::{
    ptr::{null, null_mut},
    sync::atomic::{AtomicU32, Ordering},
};
use windows_registry::CURRENT_USER;
use windows_sys::Win32::{
    Foundation::*,
    UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

const CALLBACK: u32 = WM_APP + 178;
static EVENT: AtomicU32 = AtomicU32::new(0);
const MARK: &str = "Sift.MemoryMonitor.1";
pub fn restore_existing(command: usize) -> bool {
    unsafe {
        let mut hwnd = null_mut();
        let name = wide("Sift");
        let mark = wide(MARK);
        loop {
            hwnd = FindWindowExW(null_mut(), hwnd, null(), name.as_ptr());
            if hwnd.is_null() {
                return false;
            }
            if !GetPropW(hwnd, mark.as_ptr()).is_null() {
                if PostMessageW(hwnd, CALLBACK, command, 0) == 0 {
                    ShowWindowAsync(hwnd, SW_RESTORE);
                    SetForegroundWindow(hwnd);
                }
                return true;
            }
        }
    }
}
pub fn event() -> u32 {
    EVENT.swap(0, Ordering::Relaxed)
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn fill(out: &mut [u16], s: &str) {
    for (a, b) in out.iter_mut().zip(s.encode_utf16()) {
        *a = b
    }
    if let Some(last) = out.last_mut() {
        *last = 0
    }
}
unsafe extern "system" fn callback(
    hwnd: HWND,
    msg: u32,
    w: usize,
    l: isize,
    _id: usize,
    taskbar: usize,
) -> isize {
    unsafe {
        let action = match msg {
            WM_STYLECHANGING if l != 0 && matches!(w as i32, GWL_STYLE | GWL_EXSTYLE) => {
                let style = &mut *(l as *mut STYLESTRUCT);
                style.styleNew = super::desktop::frame_style(w as i32, style.styleNew);
                return DefSubclassProc(hwnd, msg, w, l);
            }
            WM_NCPAINT => return 0,
            WM_ERASEBKGND => return 1,
            WM_NCACTIVATE => return DefSubclassProc(hwnd, msg, w, -1),
            WM_HOTKEY if w == 321 => 2,
            CALLBACK if l == 0 && w == 2 => 2,
            CALLBACK if l == 0 && w == 3 => 3,
            CALLBACK if l == 0 => 7,
            CALLBACK if l as u32 == WM_LBUTTONUP => 1,
            CALLBACK if l as u32 == WM_MBUTTONUP => 2,
            CALLBACK if l as u32 == WM_RBUTTONUP => {
                let menu = CreatePopupMenu();
                if menu.is_null() {
                    return 0;
                }
                for (id, label) in [
                    (1, "Show / hide Sift"),
                    (2, "Clean memory"),
                    (3, "Settings"),
                    (4, "Task Manager"),
                    (5, "Exit"),
                ] {
                    AppendMenuW(menu, MF_STRING, id, wide(label).as_ptr());
                }
                let mut pt = POINT::default();
                GetCursorPos(&mut pt);
                SetForegroundWindow(hwnd);
                let result = TrackPopupMenu(
                    menu,
                    TPM_RETURNCMD | TPM_RIGHTBUTTON,
                    pt.x,
                    pt.y,
                    0,
                    hwnd,
                    null(),
                );
                DestroyMenu(menu);
                PostMessageW(hwnd, WM_NULL, 0, 0);
                result as u32
            }
            _ if msg as usize == taskbar && taskbar != 0 => 6,
            _ => return DefSubclassProc(hwnd, msg, w, l),
        };
        if action != 0 {
            EVENT.store(action, Ordering::Relaxed)
        }

        0
    }
}
const DIGITS: [[u8; 5]; 10] = [
    [7, 5, 5, 5, 7],
    [2, 6, 2, 2, 7],
    [7, 1, 7, 4, 7],
    [7, 1, 7, 1, 7],
    [5, 5, 7, 1, 1],
    [7, 4, 7, 1, 7],
    [7, 4, 7, 5, 7],
    [7, 1, 2, 2, 2],
    [7, 5, 7, 5, 7],
    [7, 5, 7, 1, 7],
];
fn icon(value: u32, color: [u8; 3]) -> HICON {
    let mut image = [[20, 17, 16, 255u8]; 256];
    let label = value.min(100).to_string();
    let scale = if label.len() == 3 { 1 } else { 2 };
    let start = (16 - (4 * label.len() - 1) * scale) / 2;
    for (d, b) in label.bytes().enumerate() {
        for (row, bits) in DIGITS[(b - b'0') as usize].iter().enumerate() {
            for col in 0..3 {
                if bits & (4 >> col) == 0 {
                    continue;
                }
                for y in 0..2 {
                    for x in 0..scale {
                        let n = (3 + row * 2 + y) * 16 + start + (4 * d + col) * scale + x;
                        image[n] = [color[2], color[1], color[0], 255]
                    }
                }
            }
        }
    }
    unsafe {
        CreateIcon(
            null_mut(),
            16,
            16,
            1,
            32,
            [0; 32].as_ptr(),
            image.as_ptr().cast(),
        )
    }
}
pub struct Tray {
    hwnd: HWND,
    pub added: bool,
    hotkey: bool,
    hook: bool,
}
impl Tray {
    #[cfg(test)]
    pub fn dummy() -> Self {
        Self {
            hwnd: null_mut(),
            added: false,
            hotkey: false,
            hook: false,
        }
    }
    pub fn new(hwnd: HWND) -> Self {
        let hook = unsafe {
            SetPropW(hwnd, wide(MARK).as_ptr(), hwnd);
            let created = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
            SetWindowSubclass(hwnd, Some(callback), 178, created as usize) != 0
        };
        super::desktop::apply_frame(hwnd);
        Self {
            hwnd,
            added: false,
            hotkey: false,
            hook,
        }
    }
    fn data(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            ..Default::default()
        }
    }
    pub fn shortcut(&mut self, key: u8) -> bool {
        unsafe {
            if self.hotkey {
                UnregisterHotKey(self.hwnd, 321);
                self.hotkey = false
            }
            if key == 0 {
                return true;
            }
            self.hotkey = self.hook
                && RegisterHotKey(
                    self.hwnd,
                    321,
                    MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                    key as u32,
                ) != 0;
            self.hotkey
        }
    }
    pub fn show(&mut self, meters: [Meter; 3], p: &Prefs) {
        if !self.hook {
            return;
        }
        let mut d = self.data();
        let percent = meters[0].percent().round() as u32;
        let color = if percent >= p.danger {
            p.colors[2]
        } else if percent >= p.warn {
            p.colors[1]
        } else {
            p.colors[0]
        };
        d.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE;
        d.uCallbackMessage = CALLBACK;
        d.hIcon = icon(percent, color);
        fill(
            &mut d.szTip,
            &format!(
                "Sift   {percent}% RAM\n{} available\nPage file   {}\nSystem working set   {}",
                bytes(meters[0].free()),
                bytes(meters[1].used),
                bytes(meters[2].used)
            ),
        );
        unsafe {
            self.added = Shell_NotifyIconW(if self.added { NIM_MODIFY } else { NIM_ADD }, &d) != 0;
            DestroyIcon(d.hIcon);
        }
    }
    pub fn notify(&self, report: &str) {
        let mut d = self.data();
        d.uFlags = NIF_INFO;
        fill(&mut d.szInfoTitle, "Sift");
        fill(&mut d.szInfo, report);
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &d);
        }
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        if self.hwnd.is_null() {
            return;
        }
        unsafe {
            if self.hotkey {
                UnregisterHotKey(self.hwnd, 321);
            }
            RemovePropW(self.hwnd, wide(MARK).as_ptr());
            Shell_NotifyIconW(NIM_DELETE, &self.data());
            if self.hook {
                RemoveWindowSubclass(self.hwnd, Some(callback), 178);
            }
        }
    }
}
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub fn startup() -> bool {
    CURRENT_USER
        .open(RUN)
        .and_then(|k| k.get_string("Sift"))
        .is_ok()
}
pub fn set_startup(on: bool) -> bool {
    let Ok(key) = CURRENT_USER.create(RUN) else {
        return false;
    };
    if on {
        let Ok(path) = std::env::current_exe() else {
            return false;
        };
        key.set_string("Sift", format!("\"{}\" --tray", path.display()))
            .is_ok()
    } else {
        key.remove_value("Sift").is_ok()
    }
}
pub fn launch(path: &str, admin: bool) -> bool {
    unsafe {
        ShellExecuteW(
            null_mut(),
            wide(if admin { "runas" } else { "open" }).as_ptr(),
            wide(path).as_ptr(),
            if admin {
                windows_sys::core::w!("--elevated")
            } else {
                null()
            },
            null(),
            SW_SHOWNORMAL,
        ) as usize
            > 32
    }
}
