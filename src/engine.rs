use prism75::{
    keyboard::Board,
    pattern::{render, Palette, Settings},
    screen,
};
use std::{
    fs,
    path::PathBuf,
    sync::{LazyLock, Mutex, MutexGuard},
    thread,
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct State {
    pub options: Settings,
    pub paused: bool,
    pub quit: bool,
    pub connected: bool,
    pub status: String,
    pub sample: Option<Palette>,
    pub frames: u64,
}
static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| {
    Mutex::new(State {
        status: "Connecting to F75".into(),
        options: load(),
        ..Default::default()
    })
});
pub fn lock() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

fn config() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.with_extension("ini"))
}
fn load() -> Settings {
    let mut s = Settings::default();
    let Some(text) = config().and_then(|p| fs::read_to_string(p).ok()) else {
        return s;
    };
    for l in text.lines() {
        if let Some((key, v)) = l.split_once('=') {
            match (key, v.parse::<usize>()) {
                ("mode", Ok(i @ 0..=3)) => s.mode = i,
                ("brightness", Ok(i @ 0..=3)) => s.brightness = i,
                ("speed", Ok(i @ 0..=2)) => s.speed = i,
                ("blend", Ok(i @ 0..=3)) => s.blend = i,
                _ => {}
            }
        }
    }
    s
}
pub fn save(s: Settings) -> bool {
    config().is_some_and(|p| {
        fs::write(
            p,
            format!(
                "mode={}\nbrightness={}\nspeed={}\nblend={}\n",
                s.mode, s.brightness, s.speed, s.blend
            ),
        )
        .is_ok()
    })
}

/// Capture outside the shared lock so a slow desktop read cannot stall USB.
pub fn sampler() {
    let mut due = Instant::now();
    loop {
        {
            let st = lock();
            if st.quit {
                return;
            }
            if st.paused || !st.connected {
                drop(st);
                thread::park_timeout(Duration::from_millis(200));
                due = Instant::now();
                continue;
            }
        }
        let now = Instant::now();
        if now < due {
            thread::park_timeout(due - now);
            continue;
        }
        due += Duration::from_secs(1);
        if due <= now {
            due = now + Duration::from_secs(1);
        }
        let sample = screen::capture();
        let mut st = lock();
        if st.connected && !st.paused {
            st.sample = sample;
        }
    }
}

/// Own the HID handle on this thread and re-check identity after a disconnect.
pub fn lighting() {
    let mut device: Option<Board> = None;
    let mut fade: Option<(Palette, Palette, Instant)> = None;
    let mut phase = 0.;
    let mut last = Instant::now();
    loop {
        let (settings, paused, sample) = {
            let st = lock();
            if st.quit {
                return;
            }
            (st.options, st.paused, st.sample)
        };
        if paused {
            device = None;
            fade = None;
            let mut st = lock();
            st.connected = false;
            st.sample = None;
            drop(st);
            thread::park_timeout(Duration::from_millis(250));
            continue;
        }
        let Some(board) = device.as_ref() else {
            match Board::connect() {
                Ok(b) => {
                    let mut st = lock();
                    st.connected = true;
                    st.status = "Reading screen".into();
                    device = Some(b);
                }
                Err(e) => {
                    lock().status = e;
                    thread::park_timeout(Duration::from_secs(3));
                }
            }
            continue;
        };
        let Some(target) = sample else {
            fade = None;
            lock().status = "Waiting for screen".into();
            thread::park_timeout(Duration::from_millis(80));
            continue;
        };
        let now = Instant::now();
        let (a, b, start) = fade.get_or_insert((target, target, now));
        let current = a.fade(*b, now.duration_since(*start).as_secs_f32() / 0.68);
        if *b != target {
            // Start from the visible color even if a previous fade is unfinished.
            *a = current;
            *b = target;
            *start = now;
        }
        phase = (phase + now.duration_since(last).as_secs_f32().min(0.15) * settings.factor())
            % (std::f32::consts::TAU * 200.);
        last = now;
        let frame = render(current, phase, settings);
        if let Err(err) = board.stream(&frame) {
            device = None;
            fade = None;
            let mut st = lock();
            st.connected = false;
            st.sample = None;
            st.status = format!("USB error ({})", err.raw_os_error().unwrap_or(0));
            drop(st);
            thread::park_timeout(Duration::from_secs(2));
            continue;
        }
        {
            let mut st = lock();
            st.frames += 1;
            if st.status != "Live" {
                st.status = "Live".into();
            }
        }
        // Leave headroom for key scanning. The firmware needs a stream even for solid RGB.
        let gap = if settings.mode == 3 && current == target {
            100
        } else {
            52
        };
        thread::park_timeout(Duration::from_millis(gap).saturating_sub(now.elapsed()));
    }
}
