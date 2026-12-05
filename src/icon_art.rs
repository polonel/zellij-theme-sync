//! Dependency-free rasterization of the terminal + sun project mark.
//! Kept in the build script so release builds regenerate every icon size.
use std::{fs, io, path::Path};

type Pixel = [f32; 4];

fn blend(dst: &mut Pixel, rgb: [f32; 3], coverage: f32) {
    let a = coverage.clamp(0.0, 1.0);
    for i in 0..3 {
        dst[i] = rgb[i] * a + dst[i] * (1.0 - a);
    }
    dst[3] = a + dst[3] * (1.0 - a);
}
fn round_rect(x: f32, y: f32, left: f32, top: f32, width: f32, height: f32, radius: f32) -> f32 {
    let dx = (x - left - width / 2.0).abs() - (width / 2.0 - radius);
    let dy = (y - top - height / 2.0).abs() - (height / 2.0 - radius);
    let distance = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius;
    (0.5 - distance).clamp(0.0, 1.0)
}
fn stroke(x: f32, y: f32, ax: f32, ay: f32, bx: f32, by: f32, width: f32) -> f32 {
    let vx = bx - ax;
    let vy = by - ay;
    let t = (((x - ax) * vx + (y - ay) * vy) / (vx * vx + vy * vy)).clamp(0.0, 1.0);
    (width / 2.0 + 0.5 - (x - ax - t * vx).hypot(y - ay - t * vy)).clamp(0.0, 1.0)
}
fn art(x: f32, y: f32, variant: u8) -> Pixel {
    if variant != 0 {
        return tray_art(x, y, variant);
    }
    let mut p = [0.0; 4];
    blend(
        &mut p,
        [0.145, 0.173, 0.208],
        round_rect(x, y, 0.0, 0.0, 256.0, 256.0, 52.0),
    );
    // One continuous frame encloses both appearances. The light half is clipped
    // to the same inner rounded rectangle, with no independent tile or shadow.
    blend(
        &mut p,
        [0.51, 0.61, 0.75],
        round_rect(x, y, 33.0, 57.0, 191.0, 151.0, 22.0),
    );
    let inner = round_rect(x, y, 37.0, 61.0, 183.0, 143.0, 18.0);
    blend(&mut p, [0.075, 0.11, 0.17], inner);
    let light = if variant == 1 {
        [1.0, 0.99, 0.94]
    } else {
        [0.94, 0.95, 0.96]
    };
    blend(&mut p, light, inner * (x - 128.0).clamp(0.0, 1.0));
    let ink = [0.72, 0.83, 0.97];
    blend(&mut p, ink, stroke(x, y, 65.0, 103.0, 91.0, 128.0, 7.0));
    blend(&mut p, ink, stroke(x, y, 91.0, 128.0, 65.0, 153.0, 7.0));
    blend(&mut p, ink, stroke(x, y, 96.0, 158.0, 120.0, 158.0, 6.0));
    let gold = if variant == 1 {
        [0.83, 0.58, 0.18]
    } else {
        [0.75, 0.55, 0.23]
    };
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::TAU / 8.0;
        blend(
            &mut p,
            gold,
            stroke(
                x,
                y,
                177.0 + a.cos() * 29.0,
                128.0 + a.sin() * 29.0,
                177.0 + a.cos() * 39.0,
                128.0 + a.sin() * 39.0,
                5.0,
            ),
        );
    }
    let d = (x - 177.0).hypot(y - 128.0);
    blend(&mut p, [0.86, 0.64, 0.29], (22.0 - d).clamp(0.0, 1.0));
    blend(&mut p, [0.96, 0.76, 0.39], (18.0 - d).clamp(0.0, 1.0));
    if variant == 3 {
        blend(
            &mut p,
            [0.24, 0.28, 0.34],
            round_rect(x, y, 0.0, 0.0, 256.0, 256.0, 52.0) * 0.53,
        );
        for left in [107.0, 141.0] {
            blend(
                &mut p,
                [0.94, 0.95, 0.97],
                round_rect(x, y, left, 104.0, 15.0, 57.0, 4.0),
            );
        }
    }
    if variant == 4 {
        let badge = (x - 207.0).hypot(y - 203.0);
        blend(&mut p, [0.84, 0.22, 0.22], (29.0 - badge).clamp(0.0, 1.0));
        blend(
            &mut p,
            [1.0, 1.0, 1.0],
            round_rect(x, y, 203.0, 188.0, 8.0, 23.0, 4.0),
        );
        blend(
            &mut p,
            [1.0, 1.0, 1.0],
            (4.0 - (x - 207.0).hypot(y - 219.0)).clamp(0.0, 1.0),
        );
    }
    p
}
fn tray_art(x: f32, y: f32, variant: u8) -> Pixel {
    let mut p = [0.0; 4];
    let light = variant == 1;
    let background = if light {
        [0.90, 0.94, 0.99]
    } else {
        [0.09, 0.13, 0.20]
    };
    blend(
        &mut p,
        background,
        round_rect(x, y, 0.0, 0.0, 256.0, 256.0, 38.0),
    );
    let ink = if light {
        [0.09, 0.22, 0.40]
    } else {
        [0.83, 0.92, 1.0]
    };
    blend(&mut p, ink, stroke(x, y, 38.0, 70.0, 99.0, 128.0, 22.0));
    blend(&mut p, ink, stroke(x, y, 99.0, 128.0, 38.0, 186.0, 22.0));
    blend(&mut p, ink, stroke(x, y, 100.0, 188.0, 144.0, 188.0, 18.0));
    let gold = [0.85, 0.52, 0.08];
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::TAU / 8.0;
        blend(
            &mut p,
            gold,
            stroke(
                x,
                y,
                191.0 + a.cos() * 41.0,
                82.0 + a.sin() * 41.0,
                191.0 + a.cos() * 52.0,
                82.0 + a.sin() * 52.0,
                10.0,
            ),
        );
    }
    let d = (x - 191.0).hypot(y - 82.0);
    blend(&mut p, gold, (39.0 - d).clamp(0.0, 1.0));
    blend(&mut p, [1.0, 0.78, 0.32], (33.0 - d).clamp(0.0, 1.0));
    if variant == 3 {
        blend(
            &mut p,
            [0.16, 0.18, 0.22],
            round_rect(x, y, 0.0, 0.0, 256.0, 256.0, 42.0) * 0.62,
        );
        for left in [102.0, 143.0] {
            blend(
                &mut p,
                [1.0, 1.0, 1.0],
                round_rect(x, y, left, 92.0, 15.0, 72.0, 5.0),
            );
        }
    }
    if variant == 4 {
        let d = (x - 211.0).hypot(y - 210.0);
        blend(&mut p, [0.86, 0.14, 0.12], (38.0 - d).clamp(0.0, 1.0));
        blend(
            &mut p,
            [1.0, 1.0, 1.0],
            round_rect(x, y, 207.0, 188.0, 8.0, 27.0, 4.0),
        );
        blend(
            &mut p,
            [1.0, 1.0, 1.0],
            (5.0 - (x - 211.0).hypot(y - 222.0)).clamp(0.0, 1.0),
        );
    }
    p
}
fn image(size: usize, variant: u8) -> Vec<u8> {
    let mut dib = Vec::with_capacity(40 + size * size * 4 + size * size.div_ceil(32) * 4);
    dib.extend_from_slice(&40_u32.to_le_bytes());
    dib.extend_from_slice(&(size as i32).to_le_bytes());
    dib.extend_from_slice(&((size * 2) as i32).to_le_bytes());
    dib.extend_from_slice(&1_u16.to_le_bytes());
    dib.extend_from_slice(&32_u16.to_le_bytes());
    dib.extend_from_slice(&0_u32.to_le_bytes());
    dib.extend_from_slice(&((size * size * 4) as u32).to_le_bytes());
    dib.extend_from_slice(&[0; 16]);
    for yy in (0..size).rev() {
        for xx in 0..size {
            let mut sum = [0.0; 4];
            for sy in 0..2 {
                for sx in 0..2 {
                    let x = (xx as f32 + (sx as f32 + 0.5) / 2.0) * 256.0 / size as f32;
                    let y = (yy as f32 + (sy as f32 + 0.5) / 2.0) * 256.0 / size as f32;
                    let v = art(x, y, variant);
                    for c in 0..4 {
                        sum[c] += v[c] * 0.25;
                    }
                }
            }
            let alpha = sum[3];
            let channel = |c: usize| -> u8 {
                if alpha > 0.0 {
                    ((sum[c] / alpha) * 255.0).round().clamp(0.0, 255.0) as u8
                } else {
                    0
                }
            };
            dib.extend_from_slice(&[
                channel(2),
                channel(1),
                channel(0),
                (alpha * 255.0).round() as u8,
            ]);
        }
    }
    dib.extend_from_slice(&vec![0; size * size.div_ceil(32) * 4]);
    dib
}
pub fn write_icon(path: &Path, variant: u8) -> io::Result<()> {
    let sizes = [16, 24, 32, 48, 64, 128, 256];
    let bitmaps: Vec<_> = sizes.iter().map(|&s| image(s, variant)).collect();
    let mut ico = Vec::new();
    ico.extend_from_slice(&[0, 0, 1, 0]);
    ico.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + sizes.len() * 16;
    for (&size, bitmap) in sizes.iter().zip(&bitmaps) {
        ico.extend_from_slice(&[
            if size == 256 { 0 } else { size as u8 },
            if size == 256 { 0 } else { size as u8 },
            0,
            0,
        ]);
        ico.extend_from_slice(&1_u16.to_le_bytes());
        ico.extend_from_slice(&32_u16.to_le_bytes());
        ico.extend_from_slice(&(bitmap.len() as u32).to_le_bytes());
        ico.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += bitmap.len();
    }
    for bitmap in bitmaps {
        ico.extend_from_slice(&bitmap)
    }
    fs::write(path, ico)
}
