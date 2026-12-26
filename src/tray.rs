//! A hidden window handles tray messages. Launching a second copy opens
//! the existing menu so two workers never compete for the same LEDs.
use crate::engine::{self, lock};
use prism75::pattern::{BLENDS, LEVELS, MODES, SPEEDS};
use std::{
    mem::size_of,
    ptr::{null, null_mut},
    sync::atomic::{AtomicU32, Ordering},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

const CALLBACK: u32 = WM_APP + 1;
const MENU: u32 = WM_APP + 2;
static RESTART: AtomicU32 = AtomicU32::new(0);
const CLASS: *const u16 = w!("Prism75.Tray.1");
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn summary() -> String {
    let st = lock();
    if st.paused {
        return "Paused".into();
    }
    if st.status != "Live" {
        return st.status.clone();
    }
    if let Some(p) = st.sample {
        return format!(
            "F75   ·   {}   ·   {}   ·   {}%   ·   {}",
            p.hex(),
            MODES[st.options.mode],
            LEVELS[st.options.brightness],
            ["Full RGB", "I blend", "RG only", "I off with blue"][st.options.blend]
        );
    }
    "Waiting for screen".into()
}

unsafe fn notify(hwnd: HWND, action: u32) -> bool {
    let mut d = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as _,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_TIP | NIF_MESSAGE | NIF_ICON,
        uCallbackMessage: CALLBACK,
        ..Default::default()
    };
    d.hIcon = LoadIconW(GetModuleHandleW(null()), 101usize as _);
    if d.hIcon.is_null() {
        d.hIcon = LoadIconW(null_mut(), IDI_APPLICATION);
    }
    let label = format!("Prism75  •  {}", summary());
    for (dst, c) in d.szTip.iter_mut().take(127).zip(label.encode_utf16()) {
        *dst = c;
    }
    Shell_NotifyIconW(action, &d) != 0
}

unsafe fn item(menu: HMENU, id: usize, label: &str, selected: bool) {
    let flag = if id == 0 {
        MF_GRAYED
    } else if selected {
        MF_CHECKED
    } else {
        MF_STRING
    };
    AppendMenuW(menu, flag, id, wide(label).as_ptr());
}
unsafe fn line(menu: HMENU) {
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
}

unsafe fn popup(hwnd: HWND) {
    let (s, paused, frames) = {
        let st = lock();
        (st.options, st.paused, st.frames)
    };
    let m = CreatePopupMenu();
    if m.is_null() {
        return;
    }
    item(m, 0, &format!("Prism75    /    {}", summary()), false);
    line(m);
    for (i, title) in MODES.iter().enumerate() {
        item(m, 10 + i, title, s.mode == i);
    }
    line(m);
    let levels = CreatePopupMenu();
    for (i, level) in LEVELS.iter().enumerate() {
        item(levels, 20 + i, &format!("{level}%"), s.brightness == i);
    }
    AppendMenuW(m, MF_POPUP, levels as usize, w!("Brightness"));
    let speed = CreatePopupMenu();
    for (i, x) in SPEEDS.iter().enumerate() {
        item(speed, 30 + i, x, s.speed == i);
    }
    AppendMenuW(m, MF_POPUP, speed as usize, w!("Motion speed"));
    let blend = CreatePopupMenu();
    for (i, name) in BLENDS.iter().enumerate() {
        item(blend, 50 + i, name, s.blend == i);
    }
    AppendMenuW(m, MF_POPUP, blend as usize, w!("I key compensation"));
    line(m);
    item(
        m,
        40,
        if paused {
            "Resume screen sync"
        } else {
            "Pause screen sync"
        },
        false,
    );
    item(m, 41, "Connection details", false);
    item(m, 42, "Exit Prism75", false);
    let mut pt = POINT::default();
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(
        m,
        TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
        pt.x,
        pt.y,
        0,
        hwnd,
        null(),
    );
    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(m);
    match cmd {
        10..=13 | 20..=23 | 30..=32 | 50..=53 => {
            let settings = {
                let mut st = lock();
                match cmd {
                    10..=13 => st.options.mode = (cmd - 10) as usize,
                    20..=23 => st.options.brightness = (cmd - 20) as usize,
                    30..=32 => st.options.speed = (cmd - 30) as usize,
                    _ => st.options.blend = (cmd - 50) as usize,
                }
                st.options
            };
            if !engine::save(settings) {
                MessageBoxW(hwnd,w!("The change is active for this session. Prism75 could not save the settings beside the app."),w!("Prism75"),MB_ICONINFORMATION);
            }
        }
        40 => {
            let mut st = lock();
            st.paused = !paused;
            st.sample = None;
            if paused {
                st.status = "Resuming".into();
            }
        }
        41 => {
            let detail=format!("{}\n\nWired AULA F75   ·   USB 258A:010C\nFrames accepted this session: {frames}\nPrimary display   ·   128 × 72 samples every second\n\nScreen colors stay in memory. Pause or exit to stop sampling and let the keyboard resume its saved effect.",summary());
            MessageBoxW(
                hwnd,
                wide(&detail).as_ptr(),
                w!("Prism75  /  Connection"),
                MB_ICONINFORMATION,
            );
        }
        42 => {
            DestroyWindow(hwnd);
            return;
        }
        _ => {}
    }
    notify(hwnd, NIM_MODIFY);
}

unsafe extern "system" fn window(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        CALLBACK => {
            if matches!(lp as u32, WM_LBUTTONUP | WM_RBUTTONUP | WM_CONTEXTMENU) {
                popup(hwnd);
            }
        }
        MENU => popup(hwnd),
        WM_TIMER => {
            let frames = lock().frames;
            SetWindowTextW(
                hwnd,
                wide(&format!("Prism75 | {} | {frames} frames", summary())).as_ptr(),
            );
            notify(hwnd, NIM_MODIFY);
        }
        WM_DESTROY => {
            notify(hwnd, NIM_DELETE);
            PostQuitMessage(0);
        }
        m if m != 0 && m == RESTART.load(Ordering::Relaxed) => {
            notify(hwnd, NIM_ADD);
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}

pub fn run() {
    unsafe {
        let exit = std::env::args().any(|s| s == "--exit");
        let mutex = CreateMutexW(null(), 0, w!("Local\\Prism75.Wired.1"));
        if mutex.is_null() {
            return;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS || exit {
            let hwnd = FindWindowW(CLASS, null());
            if !hwnd.is_null() {
                PostMessageW(hwnd, if exit { WM_CLOSE } else { MENU }, 0, 0);
            }
            CloseHandle(mutex);
            return;
        }
        let inst = GetModuleHandleW(null());
        RESTART.store(
            RegisterWindowMessageW(w!("TaskbarCreated")),
            Ordering::Relaxed,
        );
        let wc = WNDCLASSW {
            hInstance: inst,
            lpfnWndProc: Some(window),
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            CLASS,
            w!("Prism75"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            inst,
            null(),
        );
        if hwnd.is_null() || !notify(hwnd, NIM_ADD) {
            MessageBoxW(
                null_mut(),
                w!("Could not add the tray icon. Please restart Prism75."),
                w!("Prism75"),
                MB_ICONERROR,
            );
            CloseHandle(mutex);
            return;
        }
        SetTimer(hwnd, 1, 1500, None);
        let light = std::thread::spawn(engine::lighting);
        let sample = std::thread::spawn(engine::sampler);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        lock().quit = true;
        light.thread().unpark();
        sample.thread().unpark();
        let _ = sample.join();
        let _ = light.join();
        CloseHandle(mutex);
    }
}
