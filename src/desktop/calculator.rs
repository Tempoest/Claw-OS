use super::paint::*;
use alloc::{format, string::String};

// Six decimal places. All intermediate arithmetic is checked, including
// the scaling needed before division.
const SCALE: i128 = 1_000_000;
const KEYS: [u8; 20] = *b"C<%/789*456-123+~0.=";

fn parse(n: &str) -> Option<i128> {
    let (a, b) = n
        .trim_start_matches('-')
        .split_once('.')
        .unwrap_or((n.trim_start_matches('-'), ""));
    let whole = a.parse::<i128>().ok()?.checked_mul(SCALE)?;
    let frac = if b.is_empty() {
        0
    } else {
        b.parse::<i128>().ok()? * 10i128.pow(6 - b.len() as u32)
    };
    let v = whole.checked_add(frac)?;
    Some(if n.starts_with('-') { -v } else { v })
}

fn eval(a: i128, op: u8, b: i128) -> Option<i128> {
    match op {
        b'+' => a.checked_add(b),
        b'-' => a.checked_sub(b),
        b'*' => a.checked_mul(b)?.checked_div(SCALE),
        b'/' => a.checked_mul(SCALE)?.checked_div(b),
        b'%' => a.checked_rem(b),
        _ => None,
    }
}

fn display(value: i128) -> String {
    let v = value.unsigned_abs();
    let unit = SCALE as u128;
    let s = format!(
        "{}{}.{:06}",
        if value < 0 { "-" } else { "" },
        v / unit,
        v % unit
    );
    s.trim_end_matches('0').trim_end_matches('.').into()
}

#[derive(Default)]
pub(super) struct Calc {
    entry: String,
    pending: Option<(i128, u8)>,
    completed: bool,
    error: Option<&'static str>,
}

impl Calc {
    pub fn key(&mut self, c: char) {
        if !c.is_ascii() {
            return;
        }
        if matches!(c, 'C' | 'c' | '\x0c') || self.error.is_some() {
            *self = Self::default();
        }
        match c {
            '0'..='9' | '.' => {
                if self.completed {
                    self.entry.clear();
                }
                self.completed = false;
                if self.entry.len() >= 17 {
                    return;
                }
                if let Some((_, frac)) = self.entry.split_once('.')
                    && (c == '.' || frac.len() >= 6)
                {
                    return;
                }
                if c == '.' && self.entry.is_empty() {
                    self.entry.push('0');
                }
                if c != '.' && self.entry == "0" {
                    self.entry.clear();
                }
                self.entry.push(c);
            }
            '~' => {
                if self.entry.starts_with('-') {
                    self.entry.remove(0);
                } else if !self.entry.is_empty() {
                    self.entry.insert(0, '-');
                }
            }
            '\x08' | '<' => {
                self.entry.pop();
                if self.entry == "-" {
                    self.entry.clear();
                }
                self.completed = false;
            }
            '+' | '-' | '*' | '/' | '%' | '=' | '\n' | '\r' => {
                let equals = matches!(c, '=' | '\n' | '\r');
                let mut value = parse(&self.entry).unwrap_or(0);
                if let Some((a, op)) = self.pending.take() {
                    if self.entry.is_empty() {
                        value = a;
                    } else if let Some(answer) = eval(a, op, value) {
                        value = answer;
                    } else {
                        self.error = Some(if value == 0 {
                            "Division by zero"
                        } else {
                            "Overflow"
                        });
                        return;
                    }
                }
                self.entry.clear();
                let result = display(value);
                if result.len() > 18 {
                    self.error = Some("Overflow");
                    return;
                }
                self.completed = equals;
                if equals {
                    self.entry = result;
                } else {
                    self.pending = Some((value, c as u8));
                }
            }
            _ => {}
        }
    }

    fn button(r: Rect, i: usize) -> Rect {
        rect(
            r.x + 18 + (i % 4) as i32 * 74,
            r.y + 135 + (i / 4) as i32 * 56,
            68,
            49,
        )
    }

    pub fn click(&mut self, r: Rect, x: i32, y: i32) {
        for (i, &key) in KEYS.iter().enumerate() {
            if Self::button(r, i).hit(x, y) {
                self.key(key as char);
                return;
            }
        }
    }

    pub fn draw(&self, c: &mut Canvas, r: Rect, accent: u32) {
        if let Some((a, op)) = self.pending {
            let label = format!("{} {}", display(a), op as char);
            c.text(
                r.x + 306 - SMALL.width(&label),
                r.y + 72,
                &label,
                &SMALL,
                accent,
            );
        }
        let label = self.error.unwrap_or(if self.entry.is_empty() {
            "0"
        } else {
            &self.entry
        });
        c.text(
            r.x + 306 - HEADING.width(label),
            r.y + 108,
            label,
            &HEADING,
            if self.error.is_some() { PINK } else { WHITE },
        );
        for (i, &key) in KEYS.iter().enumerate() {
            let b = Self::button(r, i);
            let name = match key {
                b'~' => "+/-".into(),
                b'<' => "Del".into(),
                _ => String::from(key as char),
            };
            let (bg, fg) = match key {
                b'=' => (accent, PANEL),
                b'C' => (0x442335, PINK),
                b'0'..=b'9' | b'.' => (TILE, WHITE),
                _ => (mix(PANEL, accent, 38), accent),
            };
            c.round(b, 12, bg);
            c.center(b.x + 34, b.y + 30, &name, &UI, fg);
        }
    }
}

#[test_case]
fn decimal_arithmetic() {
    let mut calc = Calc::default();
    for key in "33/2=".chars() {
        calc.key(key);
    }
    assert_eq!(calc.entry, "16.5");
    for key in "-.5=".chars() {
        calc.key(key);
    }
    assert_eq!(calc.entry, "16");
    for key in "/0=".chars() {
        calc.key(key);
    }
    assert_eq!(calc.error, Some("Division by zero"));
    for key in "2+3=".chars() {
        calc.key(key);
    }
    assert_eq!(calc.entry, "5");
    for key in "c99999999999999999*99999999999999999=".chars() {
        calc.key(key);
    }
    assert_eq!(calc.error, Some("Overflow"));
}
