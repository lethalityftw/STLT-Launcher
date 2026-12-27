// Tray icon and notifications, using Win32 directly so no extra crate is needed.
#![cfg_attr(not(windows), allow(dead_code, unused_imports))]
use std::{ptr::{null, null_mut}, sync::{atomic::{AtomicIsize, Ordering}, Mutex}};

static TRAY: AtomicIsize = AtomicIsize::new(0);
static JOB: Mutex<String> = Mutex::new(String::new());
const CALLBACK: u32 = 0x8001; // WM_APP + 1

#[repr(C)]
struct IconData { size: u32, hwnd: isize, id: u32, flags: u32, message: u32, icon: isize, tip: [u16; 128],
    state: u32, mask: u32, info: [u16; 256], version: u32, title: [u16; 64], info_flags: u32, guid: [u32; 4], balloon: isize }
#[repr(C)]
struct Class { style: u32, proc_: unsafe extern "system" fn(isize, u32, usize, isize) -> isize, class_extra: i32, window_extra: i32,
    instance: isize, icon: isize, cursor: isize, brush: isize, menu: *const u16, name: *const u16 }
#[repr(C)]
struct Msg { hwnd: isize, message: u32, w: usize, l: isize, time: u32, x: i32, y: i32, private: u32 }

#[cfg_attr(windows, link(name = "user32"))]
extern "system" {
    fn RegisterClassW(c: *const Class) -> u16;
    fn CreateWindowExW(ex: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32,
        parent: isize, menu: isize, instance: isize, param: isize) -> isize;
    fn DefWindowProcW(h: isize, m: u32, w: usize, l: isize) -> isize;
    fn GetMessageW(m: *mut Msg, h: isize, min: u32, max: u32) -> i32;
    fn DispatchMessageW(m: *const Msg) -> isize;
    fn FindWindowExW(parent: isize, after: isize, class: *const u16, title: *const u16) -> isize;
    fn GetWindowThreadProcessId(h: isize, pid: *mut u32) -> u32;
    fn GetForegroundWindow() -> isize;
    fn ShowWindow(h: isize, cmd: i32) -> i32;
    fn SetForegroundWindow(h: isize) -> i32;
    fn PostMessageW(h: isize, m: u32, w: usize, l: isize) -> i32;
    fn LoadIconW(instance: isize, name: usize) -> isize;
    fn CreatePopupMenu() -> isize;
    fn AppendMenuW(menu: isize, flags: u32, id: usize, text: *const u16) -> i32;
    fn TrackPopupMenu(menu: isize, flags: u32, x: i32, y: i32, r: i32, h: isize, rect: *const u8) -> i32;
    fn DestroyMenu(menu: isize) -> i32;
    fn GetCursorPos(p: *mut [i32; 2]) -> i32;
}
#[cfg_attr(windows, link(name = "shell32"))]
extern "system" { fn Shell_NotifyIconW(action: u32, data: *const IconData) -> i32; }
#[cfg_attr(windows, link(name = "kernel32"))]
extern "system" { fn GetModuleHandleW(name: *const u16) -> isize; }

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }

fn copy(into: &mut [u16], text: &str) {
    let max = into.len() - 1;
    for (slot, c) in into[..max].iter_mut().zip(text.encode_utf16()) { *slot = c; }
}

fn data(hwnd: isize) -> IconData {
    // SAFETY: every field is a number or an array of numbers, so all zeroes is valid.
    let mut d: IconData = unsafe { std::mem::zeroed() };
    d.size = std::mem::size_of::<IconData>() as u32;
    d.hwnd = hwnd;
    d.id = 1;
    d
}

/// This launcher's own window. A folder with the same name belongs to another process.
unsafe fn main_window() -> isize {
    let title = wide("STLT Launcher");
    let mut h = 0;
    loop {
        h = FindWindowExW(0, h, null(), title.as_ptr());
        let mut pid = 0;
        if h != 0 { GetWindowThreadProcessId(h, &mut pid); }
        if h == 0 || pid == std::process::id() { return h; }
    }
}

unsafe fn open() { let h = main_window(); ShowWindow(h, 9); SetForegroundWindow(h); }

unsafe extern "system" fn handle(h: isize, m: u32, w: usize, l: isize) -> isize {
    if m == CALLBACK {
        match l as u32 {
            0x202 | 0x405 => open(), // left click, or click on the notification
            0x205 => {
                let menu = CreatePopupMenu();
                AppendMenuW(menu, 0, 1, wide("Open STLT Launcher").as_ptr());
                AppendMenuW(menu, 0, 2, wide("Exit").as_ptr());
                let mut at = [0; 2];
                GetCursorPos(&mut at);
                SetForegroundWindow(h);
                let choice = TrackPopupMenu(menu, 0x102, at[0], at[1], 0, h, null());
                DestroyMenu(menu);
                if choice == 1 { open(); }
                if choice == 2 { open(); PostMessageW(main_window(), 0x10, 0, 0); }
            }
            _ => {}
        }
        return 0;
    }
    DefWindowProcW(h, m, w, l)
}

/// Adds the tray icon. Its thread sleeps until the icon is clicked.
pub fn start() {
    #[cfg(windows)]
    std::thread::spawn(|| unsafe {
        let instance = GetModuleHandleW(null());
        let name = wide("STLTTray");
        let class = Class { style: 0, proc_: handle, class_extra: 0, window_extra: 0, instance, icon: 0, cursor: 0, brush: 0, menu: null(), name: name.as_ptr() };
        RegisterClassW(&class);
        let h = CreateWindowExW(0, name.as_ptr(), name.as_ptr(), 0, 0, 0, 0, 0, 0, 0, instance, 0);
        if h == 0 { return; }
        let mut d = data(h);
        d.flags = 1 | 2 | 4;
        d.message = CALLBACK;
        d.icon = LoadIconW(instance, 1); // the icon embedded by build.rs
        if d.icon == 0 { d.icon = LoadIconW(0, 32512); }
        copy(&mut d.tip, "STLT Launcher");
        Shell_NotifyIconW(0, &d);
        TRAY.store(h, Ordering::SeqCst);
        let mut msg = Msg { hwnd: null_mut::<u8>() as isize, message: 0, w: 0, l: 0, time: 0, x: 0, y: 0, private: 0 };
        while GetMessageW(&mut msg, 0, 0, 0) > 0 { DispatchMessageW(&msg); }
    });
}

pub fn stop() {
    #[cfg(windows)]
    unsafe { Shell_NotifyIconW(2, &data(TRAY.load(Ordering::SeqCst))); }
}

/// Remembers which game is downloading, for the notification text.
pub fn set_job(title: &str) { if let Ok(mut j) = JOB.lock() { *j = title.to_string(); } }

/// Tells the user a download finished, unless they are already looking at the launcher.
pub fn downloaded() {
    #[cfg(windows)]
    unsafe {
        if GetForegroundWindow() == main_window() { return; }
        let mut d = data(TRAY.load(Ordering::SeqCst));
        d.flags = 0x10;
        copy(&mut d.title, "Download finished");
        copy(&mut d.info, &JOB.lock().map(|j| j.clone()).unwrap_or_default());
        Shell_NotifyIconW(1, &d);
    }
}
