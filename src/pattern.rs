use crate::keyboard::{Frame, SLOTS};

type Color = [f32; 3];
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub base: Color,
    pub accent: Color,
}
fn mix(a: Color, b: Color, w: f32) -> Color {
    std::array::from_fn(|i| a[i] + w * (b[i] - a[i]))
}
impl Palette {
    pub fn fade(self, to: Self, amount: f32) -> Self {
        let w = amount.clamp(0., 1.);
        let w = w * w * (3. - 2. * w);
        Self {
            base: mix(self.base, to.base, w),
            accent: mix(self.accent, to.accent, w),
        }
    }
    pub fn hex(self) -> String {
        let [r, g, b] = self.base.map(|x| x.round() as u8);
        format!("#{r:02X}{g:02X}{b:02X}")
    }
}
pub const MODES: [&str; 4] = ["Aurora", "Ripple", "Twin comets", "Solid"];
pub const LEVELS: [usize; 4] = [25, 50, 75, 100];
pub const SPEEDS: [&str; 3] = ["Slow", "Normal", "Fast"];
pub const BLENDS: [&str; 4] = [
    "Off",
    "Blend nearby keys",
    "Red and green only (whole board)",
    "Turn off I when blue is needed",
];
const I_KEY: usize = 50;
const OFF_WITH_BLUE: usize = 3;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub mode: usize,
    pub brightness: usize,
    pub speed: usize,
    pub blend: usize,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: 0,
            brightness: 2,
            speed: 1,
            blend: OFF_WITH_BLUE,
        }
    }
}
impl Settings {
    pub fn factor(self) -> f32 {
        [0.50, 1., 1.65][self.speed]
    }
}
// ANSI F75 LED indices with physical key centres in key units.
// Wide keys and function-row gaps break the electrical column alignment.
pub const ROWS: [&[(usize, f32)]; 6] = [
    &[
        (0, 0.5),
        (12, 2.),
        (18, 3.),
        (24, 4.),
        (30, 5.),
        (36, 6.5),
        (42, 7.5),
        (48, 8.5),
        (54, 9.5),
        (60, 11.),
        (66, 12.),
        (72, 13.),
        (78, 14.),
    ],
    &[
        (1, 0.5),
        (7, 1.5),
        (13, 2.5),
        (19, 3.5),
        (25, 4.5),
        (31, 5.5),
        (37, 6.5),
        (43, 7.5),
        (49, 8.5),
        (55, 9.5),
        (61, 10.5),
        (67, 11.5),
        (73, 12.5),
        (79, 14.),
        (85, 15.75),
    ],
    &[
        (2, 0.75),
        (8, 2.),
        (14, 3.),
        (20, 4.),
        (26, 5.),
        (32, 6.),
        (38, 7.),
        (44, 8.),
        (50, 9.),
        (56, 10.),
        (62, 11.),
        (68, 12.),
        (74, 13.),
        (80, 14.25),
        (86, 15.75),
    ],
    &[
        (3, 0.875),
        (9, 2.25),
        (15, 3.25),
        (21, 4.25),
        (27, 5.25),
        (33, 6.25),
        (39, 7.25),
        (45, 8.25),
        (51, 9.25),
        (57, 10.25),
        (63, 11.25),
        (69, 12.25),
        (81, 13.875),
        (87, 15.75),
    ],
    &[
        (4, 1.125),
        (10, 2.75),
        (16, 3.75),
        (22, 4.75),
        (28, 5.75),
        (34, 6.75),
        (40, 7.75),
        (46, 8.75),
        (52, 9.75),
        (58, 10.75),
        (64, 11.75),
        (70, 13.125),
        (82, 14.5),
        (88, 15.75),
    ],
    &[
        (5, 0.625),
        (11, 1.875),
        (17, 3.125),
        (35, 6.875),
        (53, 10.625),
        (59, 11.875),
        (77, 13.5),
        (83, 14.5),
        (89, 15.5),
    ],
];

// I is slot 50 at (9, 2). Use physical positions so that the staggered rows
// above and below I get the same gentle falloff as U and O.
fn compensate(c: Color, x: f32, y: f32, blend: usize) -> Color {
    let [r, g, b] = c;
    if blend == 0 || blend == OFF_WITH_BLUE || b == 0. {
        return c;
    }
    let excess = (b - r.max(g)).max(0.);
    if blend == 2 {
        // Keep an entirely blue scene visible as amber on every key.
        return [r + 0.80 * excess, g + 0.40 * excess, 0.];
    }
    let d2 = (x - 9.).powi(2) + (y - 2.).powi(2);
    if d2 >= 2.4 * 2.4 {
        return c;
    }
    let weight = (1. - d2 / (2.4 * 2.4)).powi(3);
    // Soften the yellow cast of whites. Introduce a little green in deep
    // blue scenes so the broken LED doesn't look like a completely dark key.
    let gain = 1. - 0.34 * b / r.max(g).max(b);
    let rg = [r * gain, g * gain + 0.21 * excess, 0.];
    mix(c, rg, weight)
}

/// Map animation time in seconds to key centers, then apply the brightness
/// setting and the selected workaround for the I key's failed blue channel.
pub fn render(p: Palette, t: f32, s: Settings) -> Frame {
    let brightness = LEVELS[s.brightness] as f32 / 100.;
    let mut out = [[0; 3]; SLOTS];
    // Preserve the dominant hue on dark desktops while keeping the keys legible.
    let max = p.base.into_iter().fold(0f32, f32::max);
    let body = if max < 6. {
        [22., 29., 54.]
    } else {
        p.base.map(|v| v * (105. / max).max(1.))
    };
    for (row, keys) in ROWS.iter().enumerate() {
        for &(idx, x) in *keys {
            let y = row as f32;
            let (crest, glow) = match s.mode {
                0 => {
                    let ridge = 2.55
                        + 1.95 * (x * 0.44 - t * 1.46).sin()
                        + 0.46 * (x * 0.85 + t * 0.95).cos();
                    let dy = y - ridge;
                    (
                        (-dy * dy * 1.15).exp(),
                        0.60 + 0.22 * (x * 0.55 - y * 0.48 - t * 1.33).cos(),
                    )
                }
                1 => {
                    let r = ((x - 8.).powi(2) + ((y - 2.5) * 1.38).powi(2)).sqrt();
                    let wave = 0.5 + 0.5 * (r * 1.18 - t * 2.35).cos();
                    (wave.powi(5), 0.5 + 0.42 * wave)
                }
                2 => {
                    let mut trail = 0f32;
                    for direction in [-1., 1.] {
                        let dx = (direction * (x - 8.) - t * 5.2 + 2.).rem_euclid(21.) - 2.;
                        let dy = y - 2.5 - direction * 1.8 * (t * 1.55 + dx * 0.16).sin();
                        let spread = if dx > 0. { 1.8 } else { 0.1 };
                        trail = trail.max((-dx * dx * spread - dy * dy * 0.7).exp());
                    }
                    (trail, 0.68)
                }
                _ => (0., 1.),
            };
            let c = if s.mode == 3 {
                p.base
            } else {
                let ribbon = mix(body.map(|v| v * glow), p.accent, crest * 0.86);
                mix(ribbon, [255.; 3], crest.powi(5) * 0.23)
            };
            out[idx] = compensate(c, x, y, s.blend).map(|v| (v * brightness).round() as u8);
        }
    }
    // Check the final LED bytes so rounding noise during fades cannot blank I.
    if s.blend == OFF_WITH_BLUE && out[I_KEY][2] != 0 {
        out[I_KEY] = [0; 3];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    const P: Palette = Palette {
        base: [180., 12., 14.],
        accent: [0., 170., 230.],
    };
    #[test]
    fn keys_are_unique() {
        let mut seen = [false; 126];
        for &(i, _) in ROWS.into_iter().flatten() {
            assert!(!seen[i]);
            seen[i] = true;
        }
        assert_eq!(seen.into_iter().filter(|&v| v).count(), 80);
        assert!(!seen[84]);
    }
    #[test]
    fn patterns_move_and_solid_matches() {
        for mode in 0..4 {
            let s = Settings {
                mode,
                brightness: 3,
                speed: 1,
                blend: 1,
            };
            let a = render(P, 0., s);
            let b = render(P, 1., s);
            if mode == 3 {
                assert_eq!(a, b);
                assert_eq!(a[35], [180, 12, 14]);
            } else {
                assert_ne!(a, b);
            }
        }
    }
    #[test]
    fn fade_clamps() {
        let other = Palette {
            base: [0.; 3],
            accent: [15.; 3],
        };
        assert_eq!(P.fade(other, -0.1), P);
        assert_eq!(P.fade(other, 2.), other);
    }
    fn solid(base: Color, blend: usize) -> Frame {
        render(
            Palette { base, accent: base },
            0.,
            Settings {
                mode: 3,
                brightness: 3,
                speed: 1,
                blend,
            },
        )
    }
    #[test]
    fn blue_gradually_returns_around_i() {
        let frame = solid([0., 0., 255.], 1);
        assert_eq!(frame[50], [0, 54, 0]);
        assert_eq!(frame[44], frame[56]);
        for near in [44, 56, 43, 49, 45, 51] {
            assert!((1..255).contains(&frame[near][2]));
        }
        assert!(frame[44][2] < frame[38][2]);
        assert_eq!(frame[32], [0, 0, 255]);
        assert_eq!(frame[35], [0, 0, 255]);
    }
    #[test]
    fn warm_and_black_are_preserved() {
        for c in [[0.; 3], [255., 0., 0.], [0., 255., 0.], [132., 76., 0.]] {
            assert_eq!(solid(c, 0), solid(c, 1));
            assert_eq!(solid(c, 0), solid(c, 2));
        }
        assert_eq!(solid([255.; 3], 0)[50], [255; 3]);
        assert_eq!(solid([255.; 3], 1)[50], [168, 168, 0]);
        let amber = solid([0., 0., 255.], 2);
        assert_eq!(
            amber.iter().filter(|&&key| key == [204, 102, 0]).count(),
            80
        );
    }
    #[test]
    fn only_i_turns_off_when_blue_is_needed() {
        assert_eq!(Settings::default().blend, OFF_WITH_BLUE);
        for c in [
            [0., 0., 255.],
            [255.; 3],
            [0., 255., 255.],
            [128., 0., 128.],
            [255., 20., 1.],
            [25.; 3],
            [200., 0., 0.],
            [0., 255., 0.],
            [255., 255., 0.],
            [0.; 3],
        ] {
            let mut expected = solid(c, 0);
            if c[2] > 0. {
                expected[50] = [0; 3];
            }
            assert_eq!(solid(c, OFF_WITH_BLUE), expected);
        }
    }
    #[test]
    fn all_patterns_respect_blending_and_brightness() {
        for mode in 0..4 {
            for blend in 1..BLENDS.len() {
                for brightness in 0..4 {
                    let opts = Settings {
                        mode,
                        brightness,
                        blend,
                        speed: 1,
                    };
                    let frame = render(P, 1.5, opts);
                    if blend == OFF_WITH_BLUE {
                        let mut original = render(P, 1.5, Settings { blend: 0, ..opts });
                        if original[50][2] != 0 {
                            original[50] = [0; 3];
                        }
                        assert_eq!(frame, original);
                    }
                    assert_eq!(frame[50][2], 0);
                    assert!(frame.iter().all(|c| blend != 2 || c[2] == 0));
                    assert!(frame
                        .iter()
                        .flatten()
                        .all(|&v| v as usize <= (255 * LEVELS[brightness] + 50) / 100));
                }
            }
        }
    }
}
