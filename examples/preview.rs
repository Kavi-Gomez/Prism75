//! Regenerate the README diagram with synthetic colors, without reading a
//! desktop or connecting to a keyboard. Run from the project root.
use prism75::pattern::{render, Palette, Settings, ROWS};
use std::fmt::Write;

fn main() -> std::io::Result<()> {
    let palette = Palette {
        base: [114., 72., 255.],
        accent: [15., 245., 232.],
    };
    let frame = render(
        palette,
        1.02,
        Settings {
            brightness: 3,
            blend: 0,
            ..Settings::default()
        },
    );
    let mut svg = String::from(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1000 314" role="img" aria-label="Prism75 Aurora effect on an 80-key F75">
<rect width="1000" height="314" rx="20" fill="#0d1020"/>
<g font-family="Segoe UI,Arial,sans-serif" fill="#f5f6ff">
<text x="42" y="122" font-size="50" font-weight="700" letter-spacing="-2">Prism75</text>
<text x="45" y="165" font-size="19" fill="#adb4d2">AULA F75 · USB</text>
<circle cx="52" cy="211" r="7" fill="#0ff5e8"/>
<text x="70" y="217" font-size="18">Aurora</text>
</g>
<rect x="315" y="23" width="658" height="268" rx="22" fill="#181c31" stroke="#393d5a" stroke-width="2"/>
<circle cx="935" cy="57" r="16" fill="#303652" stroke="#5b617a" stroke-width="3"/>
"##,
    );
    for (row, keys) in ROWS.iter().enumerate() {
        for &(index, x) in *keys {
            let w = match index {
                79 => 2.,
                2 | 80 => 1.5,
                3 | 70 => 1.75,
                81 | 4 => 2.25,
                5 | 11 | 17 | 53 | 59 => 1.25,
                35 => 6.25,
                _ => 1.,
            };
            let left = 337. + (x - w * 0.5) * 38. + 2.;
            let top = 40 + row * 38 + if row == 0 { 0 } else { 10 };
            let width = w * 38. - 4.;
            let [r, g, b] = frame[index];
            writeln!(svg,r##"<rect x="{left}" y="{top}" width="{width}" height="33" rx="6" fill="#{r:02x}{g:02x}{b:02x}"/>"##).unwrap();
        }
    }
    svg.push_str("</svg>\n");
    std::fs::create_dir_all("docs")?;
    std::fs::write("docs/aurora.svg", svg)
}
