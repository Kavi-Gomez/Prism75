//! Screen sampling, per-key effects and wired transport for the Windows tray app.
//! The renderer is independent of the desktop and keyboard, so unit tests can
//! exercise a complete frame using a synthetic palette.
pub mod keyboard;
pub mod pattern;
pub mod screen;
