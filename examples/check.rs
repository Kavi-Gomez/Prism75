//! Run "cargo run --release --example check" for a read-only check.
//! Add "-- --live" to run the default effect for six seconds.
use prism75::{
    keyboard::Board,
    pattern::{render, Settings},
    screen,
};
use std::time::{Duration, Instant};
use windows_sys::Win32::UI::HiDpi::*;
fn main() -> Result<(), String> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let live = std::env::args().any(|s| s == "--live");
    let board = Board::connect()?;
    println!("Wired F75, model 0x{:04X}", board.model);
    let mut sent = 0;
    let start = Instant::now();
    let mut next = start;
    let mut p = None;
    for _ in 0..if live { 6 } else { 1 } {
        let sample = Instant::now();
        let palette = screen::capture().ok_or("screen capture failed")?;
        println!(
            "sample {:.1} ms, dominant {}, frames accepted {sent}",
            sample.elapsed().as_secs_f64() * 1000.,
            palette.hex()
        );
        next += Duration::from_secs(1);
        while live && Instant::now() < next {
            let frame = render(
                p.unwrap_or(palette)
                    .fade(palette, sample.elapsed().as_secs_f32() / 0.68),
                start.elapsed().as_secs_f32(),
                Settings::default(),
            );
            board.stream(&frame).map_err(|e| e.to_string())?;
            sent += 1;
            std::thread::sleep(Duration::from_millis(50));
        }
        p = Some(palette);
    }
    println!(
        "Accepted {sent} temporary frames in {:.2}s",
        start.elapsed().as_secs_f64()
    );
    Ok(())
}
