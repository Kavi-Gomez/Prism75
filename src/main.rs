#![windows_subsystem = "windows"]
mod engine;
mod tray;
use windows_sys::Win32::UI::HiDpi::*;
fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    tray::run()
}
