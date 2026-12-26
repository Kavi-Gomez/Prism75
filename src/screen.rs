//! Only a small RGB thumbnail exists in memory during each sample.
use crate::pattern::Palette;
use std::{
    mem::size_of,
    ptr::{copy_nonoverlapping, null_mut},
};
use windows_sys::Win32::{Graphics::Gdi::*, UI::WindowsAndMessaging::*};
const W: i32 = 128;
const H: i32 = 72;
pub const COUNT: usize = (W * H) as usize;

pub fn capture() -> Option<Palette> {
    let mut pixels = [0u32; COUNT];
    unsafe {
        let width = GetSystemMetrics(SM_CXSCREEN);
        let height = GetSystemMetrics(SM_CYSCREEN);
        if width <= 0 || height <= 0 {
            return None;
        }
        let dc = GetDC(null_mut());
        if dc.is_null() {
            return None;
        }
        let mem = CreateCompatibleDC(dc);
        if mem.is_null() {
            ReleaseDC(null_mut(), dc);
            return None;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: W,
                biHeight: -H,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut raw = null_mut();
        let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut raw, null_mut(), 0);
        let mut ok = false;
        if !bmp.is_null() && !raw.is_null() {
            let prev = SelectObject(mem, bmp);
            if !prev.is_null() {
                // Nearest-neighbour keeps a color histogram meaningful across hard edges.
                SetStretchBltMode(mem, COLORONCOLOR);
                ok = StretchBlt(
                    mem,
                    0,
                    0,
                    W,
                    H,
                    dc,
                    0,
                    0,
                    width,
                    height,
                    SRCCOPY | CAPTUREBLT,
                ) != 0
                    && GdiFlush() != 0;
                if ok {
                    copy_nonoverlapping(raw.cast::<u32>(), pixels.as_mut_ptr(), COUNT);
                }
                SelectObject(mem, prev);
            }
        }
        if !bmp.is_null() {
            DeleteObject(bmp);
        }
        DeleteDC(mem);
        ReleaseDC(null_mut(), dc);
        if !ok {
            return None;
        }
    }
    Some(analyze(&pixels))
}

#[derive(Default, Clone, Copy)]
struct Bin {
    count: u32,
    sum: [u32; 3],
}
impl Bin {
    fn mean(&self) -> [f32; 3] {
        self.sum.map(|x| x as f32 / self.count.max(1) as f32)
    }
}

// Keep four high bits per channel to group very similar shades. Accumulate
// the full eight-bit values so the winning color retains the original detail.
fn analyze(pixels: &[u32]) -> Palette {
    let mut bins = [Bin::default(); 4096];
    for &p in pixels {
        let rgb = [(p >> 16) & 255, (p >> 8) & 255, p & 255];
        let index = ((rgb[0] >> 4) << 8) | ((rgb[1] >> 4) << 4) | (rgb[2] >> 4);
        let b = &mut bins[index as usize];
        b.count += 1;
        for (sum, c) in b.sum.iter_mut().zip(rgb) {
            *sum += c;
        }
    }
    let base = bins.iter().max_by_key(|b| b.count).unwrap().mean();
    let mut accent = None;
    let mut best = 0.;
    for bin in &bins {
        if bin.count < ((pixels.len() / 500) as u32).max(1) {
            continue;
        }
        let c = bin.mean();
        let spread = c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2]);
        let delta = (0..3).map(|i| (c[i] - base[i]).abs()).fold(0f32, f32::max);
        if delta < 45. || spread < 35. {
            continue;
        }
        // A small colorful object can supply the crest without taking over the
        // background. Only accent selection uses this score.
        let score = (bin.count as f32).sqrt() * spread * delta.sqrt();
        if score > best {
            accent = Some(c);
            best = score;
        }
    }
    // When a page is monochrome, give the moving crest an iridescent edge.
    let accent = accent.unwrap_or_else(|| {
        let [r, g, b] = base;
        if r.max(g).max(b) - r.min(g).min(b) < 28. {
            if r + g + b < 345. {
                [63., 174., 255.]
            } else {
                [143., 110., 255.]
            }
        } else {
            [
                r * 0.45 + b * 0.55,
                g * 0.45 + r * 0.55,
                b * 0.45 + g * 0.55,
            ]
        }
    });
    Palette { base, accent }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn majority_beats_saturation() {
        let p = analyze(&[0x101010, 0x111111, 0x121212, 0xff0000, 0xff0000]);
        assert_eq!(p.base, [17.; 3]);
        assert_eq!(p.accent, [255., 0., 0.]);
    }
    #[test]
    fn primary_channels_and_alpha() {
        for (color, expected) in [
            (0xffff0000, [255., 0., 0.]),
            (0x00ff00, [0., 255., 0.]),
            (0x0000ff, [0., 0., 255.]),
            (0, [0.; 3]),
            (0xffffff, [255.; 3]),
        ] {
            assert_eq!(analyze(&[color; COUNT]).base, expected);
        }
    }
}
