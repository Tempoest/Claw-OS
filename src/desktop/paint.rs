pub const WIDTH: i32 = 1280;
pub const HEIGHT: i32 = 800;
pub const PIXELS: usize = (WIDTH * HEIGHT) as usize;
pub const WHITE: u32 = 0xf3f3ff;
pub const MUTED: u32 = 0xa2a4c1;
pub const DIM: u32 = 0x35384c;
pub const PANEL: u32 = 0x171926;
pub const TILE: u32 = 0x242739;
pub const MINT: u32 = 0x70edce;
pub const LILAC: u32 = 0xb9a2ff;
pub const PEACH: u32 = 0xffb792;
pub const SKY: u32 = 0x70cfff;
pub const PINK: u32 = 0xff89ad;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
pub const fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect { x, y, w, h }
}
impl Rect {
    pub fn hit(self, x: i32, y: i32) -> bool {
        (self.x..self.x + self.w).contains(&x) && (self.y..self.y + self.h).contains(&y)
    }
    pub fn inset(self, n: i32) -> Self {
        rect(self.x + n, self.y + n, self.w - 2 * n, self.h - 2 * n)
    }
}

// Fixed-point interpolation in sRGB. T is clamped so gradients can extend off screen.
pub fn mix(a: u32, b: u32, t: i32) -> u32 {
    let t = t.clamp(0, 256) as u32;
    let rb = ((a & 0xff00ff) * (256 - t) + (b & 0xff00ff) * t) & 0xff00ff00;
    let g = ((a & 0xff00) * (256 - t) + (b & 0xff00) * t) & 0xff0000;
    (rb | g) >> 8
}

pub const UKRAINIAN: &str = "АБВГҐДЕЄЖЗИІЇЙКЛМНОПРСТУФХЦЧШЩЬЮЯабвгґдеєжзиіїйклмнопрстуфхцчшщьюя";
const GLYPHS: usize = 95 + 66;
pub struct Font {
    data: &'static [u8],
    offsets: [usize; GLYPHS],
}
impl Font {
    const fn new(data: &'static [u8]) -> Self {
        let mut offsets = [0; GLYPHS];
        let (mut i, mut pos) = (0, 0);
        while i < GLYPHS {
            offsets[i] = pos;
            pos += 5 + data[pos + 3] as usize * data[pos + 4] as usize;
            i += 1;
        }
        assert!(pos == data.len());
        Self { data, offsets }
    }
    fn glyph(&self, ch: char) -> &[u8] {
        let index = match ch {
            ' '..='~' => ch as usize - 32,
            _ => UKRAINIAN
                .chars()
                .position(|c| c == ch)
                .map_or(31, |i| 95 + i),
        };
        &self.data[self.offsets[index]..]
    }
    pub fn width(&self, label: &str) -> i32 {
        label.chars().map(|c| self.glyph(c)[0] as i32).sum()
    }
}

pub static SMALL: Font = Font::new(include_bytes!("../../assets/small.bin"));
pub static UI: Font = Font::new(include_bytes!("../../assets/ui.bin"));
pub static MONO: Font = Font::new(include_bytes!("../../assets/mono.bin"));
pub static HEADING: Font = Font::new(include_bytes!("../../assets/heading.bin"));

pub struct Canvas(pub [u32; PIXELS]);
impl Canvas {
    pub fn pixel(&mut self, x: i32, y: i32, c: u32) {
        if (0..WIDTH).contains(&x) && (0..HEIGHT).contains(&y) {
            self.0[(y * WIDTH + x) as usize] = c;
        }
    }

    pub fn blend(&mut self, x: i32, y: i32, c: u32, t: i32) {
        if (0..WIDTH).contains(&x) && (0..HEIGHT).contains(&y) {
            let p = &mut self.0[(y * WIDTH + x) as usize];
            *p = mix(*p, c, t);
        }
    }

    pub fn fill(&mut self, r: Rect, c: u32) {
        self.round(r, 0, c);
    }

    pub fn round(&mut self, r: Rect, radius: i32, c: u32) {
        let rad = radius.min(r.h / 2).min(r.w / 2).max(0);
        for y in r.y.max(0)..(r.y + r.h).min(HEIGHT) {
            let d = (rad - (y - r.y).min(r.y + r.h - 1 - y)).max(0);
            let edge = if d == 0 {
                0
            } else {
                rad * 16 - ((rad * 16).pow(2) - (d * 16 - 8).pow(2)).isqrt()
            };
            let pad = (edge + 15) / 16;
            let x0 = (r.x + pad).max(0);
            let x1 = (r.x + r.w - pad).min(WIDTH);
            if x1 > x0 {
                self.0[(y * WIDTH + x0) as usize..(y * WIDTH + x1) as usize].fill(c);
            }
            if pad * 16 != edge {
                self.blend(r.x + pad - 1, y, c, (pad * 16 - edge) * 16);
                self.blend(r.x + r.w - pad, y, c, (pad * 16 - edge) * 16);
            }
        }
    }

    pub fn frame(&mut self, r: Rect, radius: i32, border: u32, c: u32) {
        self.round(r, radius, border);
        self.round(r.inset(1), radius - 1, c);
    }

    pub fn dot(&mut self, x: i32, y: i32, r: i32, c: u32) {
        self.round(rect(x - r, y - r, 2 * r, 2 * r), r, c);
    }

    pub fn line(&mut self, x: i32, y: i32, x1: i32, y1: i32, c: u32) {
        let steps = (x1 - x).abs().max((y1 - y).abs()).max(1);
        for i in 0..=steps {
            self.pixel(x + (x1 - x) * i / steps, y + (y1 - y) * i / steps, c);
        }
    }

    pub fn text(&mut self, mut x: i32, y: i32, label: &str, font: &Font, c: u32) {
        for ch in label.chars() {
            let g = font.glyph(ch);
            let ox = x + g[1] as i8 as i32;
            let oy = y + g[2] as i8 as i32;
            for dy in 0..g[4] as i32 {
                for dx in 0..g[3] as i32 {
                    let a = g[5 + (dy * g[3] as i32 + dx) as usize];
                    if a != 0 {
                        self.blend(ox + dx, oy + dy, c, a as i32 + 1);
                    }
                }
            }
            x += g[0] as i32;
        }
    }
    pub fn center(&mut self, x: i32, y: i32, label: &str, font: &Font, c: u32) {
        self.text(x - font.width(label) / 2, y, label, font, c);
    }
}
