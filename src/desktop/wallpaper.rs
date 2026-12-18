//! Integer-only night sky. Generate once into normal RAM, never in the input loop.
use super::paint::*;

fn hash(x: i32, y: i32) -> u32 {
    let v = (x as u32).wrapping_mul(0x9e3779b9) ^ (y as u32).wrapping_mul(0x85ebca6b);
    let v = (v ^ (v >> 16)).wrapping_mul(0x7feb352d);
    v ^ (v >> 15)
}

fn sky(c: &mut Canvas) {
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let r2 = (x - 918).pow(2) + (y - 415).pow(2);
            let dither = (hash(x, y) & 7) as i32;
            let mut color = mix(0x080c19, 0x231e40, (230 - r2 / 1120).max(0) + dither);
            let band = (y - 700 + x * 2 / 5).abs();
            color = mix(color, 0x463166, (66 - band / 2).max(0) + dither);
            c.pixel(x, y, color);
        }
    }
    for i in 1..2200 {
        let v = hash(81, i);
        let x = (v % WIDTH as u32) as i32;
        let y = (hash(i, 59) % HEIGHT as u32) as i32;
        let color = [0xffffff, 0xabbaff, 0xffcfaf, 0x94dcfc][i as usize % 4];
        if i % 87 == 0 {
            for dy in -7i32..=7 {
                for dx in -7i32..=7 {
                    c.blend(x + dx, y + dy, color, 1100 / (9 + dx * dx + dy * dy) - 19);
                }
            }
            for n in -4i32..=4 {
                c.blend(x + n, y, color, 228 - 54 * n.abs());
                c.blend(x, y + n, color, 228 - 54 * n.abs());
            }
        }
        let light = if i % 11 == 0 {
            220
        } else {
            (v >> 25) as i32 + 25
        };
        c.blend(x, y, color, light);
        if i % 11 == 0 {
            c.blend(x + 1, y, color, light / 2);
            c.blend(x, y + 1, color, light / 2);
            c.blend(x + 1, y + 1, color, light / 3);
        }
    }
    for (x, y, len) in [(279, 107, 94), (1141, 617, 56), (530, 632, 150)] {
        for n in 0..len {
            let a = 180 * (len - n) / len;
            c.blend(x + n, y - n / 3, 0xb7adfc, a);
            c.blend(x + n, y - n / 3 + 1, 0xc3e7ff, a / 2);
        }
    }
}

// Rotate into planet coordinates, then project a flattened disk. Draw the
// rear half of each ring before the sphere and the near half over its face.
fn rings(c: &mut Canvas, front: bool) {
    for y in -189i32..190 {
        for x in -364i32..365 {
            let u = (x * 242 - y * 84) / 32;
            let v = (y * 242 + x * 84) / 8;
            if (v > 0) != front {
                continue;
            }
            let r = (u * u + v * v).isqrt() / 8;
            let strength = match r {
                188..=200 => (r - 188) * 6,
                201..=223 => 84,
                228..=272 => 192,
                273..=277 => 130,
                284..=306 => 164,
                307..=320 => 78,
                332..=333 => 110,
                349..=350 => 54,
                _ => continue,
            };
            let grain = (hash(r, 45) % 61) as i32 - 30;
            let col = mix(0xffdfaf, 0xad8ad6, (r - 220) * 2);
            let shadow = if !front && u > 0 {
                (-v / 4).clamp(110, 256)
            } else {
                256
            };
            c.blend(873 + x, 435 + y, col, (strength + grain) * shadow / 256);
        }
    }
}

fn planet(c: &mut Canvas, cx: i32, cy: i32, r: i32, colors: [u32; 4]) {
    let [top, mid, base, shade] = colors;
    for y in -r - 20..=r + 20 {
        for x in -r - 20..=r + 20 {
            let sq = x * x + y * y;
            let depth = r * r - sq;
            if depth < 0 {
                let glow = 75 + depth * 2 / r;
                if glow > 0 {
                    c.blend(cx + x, cy + y, mid, glow * glow / 90);
                }
                continue;
            }
            let z = depth.isqrt();
            let latitude = (y * 242 + x * 84 + z * 28) / r;
            let band = latitude + ((x + z / 2).rem_euclid(128) - 64).abs() / 9;
            let mut col = if band < 0 {
                mix(top, mid, band + 256)
            } else {
                mix(mid, base, band)
            };
            let grain = (hash(x, y) % 16) as i32;
            let variation = (hash(band.div_euclid(5), 33) % 55) as i32;
            col = mix(col, top, variation + grain);
            if matches!(band,-184..=-171|-64..=-33|35..=49|55..=59|118..=139) {
                col = mix(col, shade, 50 + grain);
            }
            let light = (z * 110 - y * 146 - x * 182) / r;
            col = mix(shade, col, light + 78 + grain / 2);
            col = mix(
                col,
                top,
                (35 - z * 46 / r).max(0) + (125 - z * 670 / r).max(0),
            );
            c.blend(cx + x, cy + y, col, (depth * 128 / r + 110).min(256));
        }
    }
}

pub fn draw(c: &mut Canvas, planets: bool) {
    sky(c);
    if planets {
        planet(c, 186, 654, 37, [0xe4d9ff, 0xa37eea, 0x6860bc, 0x221b45]);
        planet(c, 718, 155, 27, [0xc5fff9, 0x5bcfdb, 0x3973bc, 0x17203e]);
        rings(c, false);
        planet(c, 873, 435, 151, [0xffedb5, 0xffa77e, 0x9660a4, 0x34204d]);
        rings(c, true);
    }
}
