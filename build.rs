//! Draw a small three-band aurora icon and embed it with the Windows SDK.
use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let sizes = [16u32, 24, 32, 48, 64];
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut images = Vec::new();
    for size in sizes {
        let offset = (6 + 16 * sizes.len() + images.len()) as u32;
        let mask = size.div_ceil(32) * 4 * size;
        let bytes = size * size * 4;
        ico.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((40 + bytes + mask).to_le_bytes());
        ico.extend(offset.to_le_bytes());
        for field in [40, size, 2 * size, 0x00200001, 0, bytes, 0, 0, 0, 0] {
            images.extend(field.to_le_bytes());
        }
        for y in (0..size).rev() {
            for x in 0..size {
                let mut total = [0u32; 4];
                for sub in 0..16 {
                    let u = (x as f32 + ((sub % 4) as f32 + 0.5) / 4.) / size as f32;
                    let v = (y as f32 + ((sub / 4) as f32 + 0.5) / 4.) / size as f32;
                    let dx = ((u - 0.5).abs() - 0.26).max(0.);
                    let dy = ((v - 0.5).abs() - 0.26).max(0.);
                    if dx * dx + dy * dy > 0.215 * 0.215 {
                        continue;
                    }
                    let h = v + 0.098 * ((u - 0.5) * 7.3).sin();
                    let mut rgb = [15, 17, 42];
                    if (0.12..0.88).contains(&u) {
                        for (band, color) in [[69, 243, 227], [100, 154, 255], [192, 106, 255]]
                            .into_iter()
                            .enumerate()
                        {
                            if (h - 0.30 - 0.20 * band as f32).abs() < 0.073 {
                                rgb = color;
                            }
                        }
                    }
                    for i in 0..3 {
                        total[i] += rgb[2 - i];
                    }
                    total[3] += 1;
                }
                let n = total[3];
                for &c in &total[..3] {
                    images.push((c / n.max(1)) as u8);
                }
                images.push((255 * n / 16) as u8);
            }
        }
        images.resize(images.len() + mask as usize, 0);
    }
    ico.extend(images);
    fs::write(dir.join("app.ico"), ico).unwrap();
    fs::write(dir.join("app.rc"), "101 ICON \"app.ico\"\n").unwrap();
    if Command::new("rc.exe")
        .current_dir(&dir)
        .args(["/nologo", "/foapp.res", "app.rc"])
        .status()
        .is_ok_and(|s| s.success())
    {
        println!(
            "cargo:rustc-link-arg-bin=prism75={}",
            dir.join("app.res").display()
        );
    } else {
        println!("cargo:warning=rc.exe missing, using a standard tray icon");
    }
}
