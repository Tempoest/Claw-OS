use super::{
    paint::*,
    storage::{LIMIT, Store},
};
use alloc::{format, string::String};
use pc_keyboard::{
    DecodedKey::{self, RawKey, Unicode},
    KeyCode::*,
};

const COLUMNS: usize = 56;
const ROWS: usize = 14;

fn ukrainian(ch: char) -> char {
    let us = r#"qwertyuiop[]asdfghjkl;'zxcvbnm,./\QWERTYUIOP{}ASDFGHJKL:"ZXCVBNM<>?|"#;
    let ua = "йцукенгшщзхїфівапролджєячсмитьбю.ґЙЦУКЕНГШЩЗХЇФІВАПРОЛДЖЄЯЧСМИТЬБЮ,Ґ";
    if ch == '\u{60}' {
        return '\'';
    }
    us.find(ch).and_then(|i| ua.chars().nth(i)).unwrap_or(ch)
}

#[derive(Default)]
pub(super) struct Editor {
    text: String,
    cursor: usize,
    store: Option<Store>,
    dirty: bool,
    failed: bool,
    pub ua: bool,
}

impl Editor {
    pub fn load() -> Self {
        if let Some((store, text)) = Store::load() {
            Self {
                cursor: text.len(),
                text,
                store: Some(store),
                ..Self::default()
            }
        } else {
            Self::default()
        }
    }

    // Include empty lines and a final empty row after a newline or hard wrap.
    fn rows(&self) -> impl Iterator<Item = (usize, &str)> {
        let mut start = 0;
        core::iter::from_fn(move || {
            let tail = self.text.get(start..)?;
            let line = tail.chars().take(COLUMNS).take_while(|&ch| ch != '\n');
            let (cols, len) = line.fold((0, 0), |(cols, bytes), ch| {
                (cols + 1, bytes + ch.len_utf8())
            });
            let at = start;
            start += len + usize::from(cols < COLUMNS);
            Some((at, &tail[..len]))
        })
    }

    fn location(&self) -> (usize, usize) {
        let (row, (offset, _)) = self
            .rows()
            .enumerate()
            .take_while(|(_, (i, _))| *i <= self.cursor)
            .last()
            .unwrap();
        (row, self.text[offset..self.cursor].chars().count())
    }

    fn jump(&mut self, row: usize, column: usize) {
        let target = self.rows().nth(row).map(|(i, s)| {
            i + s
                .char_indices()
                .nth(column.min(COLUMNS - 1))
                .map_or(s.len(), |(n, _)| n)
        });
        if let Some(t) = target {
            self.cursor = t;
        }
    }

    fn save(&mut self) {
        if let Some(store) = &mut self.store {
            self.failed = !store.save(&self.text);
            if !self.failed {
                self.dirty = false;
            }
        }
    }

    pub fn key(&mut self, key: DecodedKey) {
        let old_len = self.text.len();
        match key {
            Unicode('\x13') => self.save(),
            Unicode(ch @ (' '..='~' | '\n')) if old_len < LIMIT => {
                let ch = if self.ua { ukrainian(ch) } else { ch };
                if old_len + ch.len_utf8() <= LIMIT {
                    self.text.insert(self.cursor, ch);
                    self.cursor += ch.len_utf8();
                }
            }
            Unicode('\x08') if self.cursor > 0 => {
                self.cursor = self.text.floor_char_boundary(self.cursor - 1);
                self.text.remove(self.cursor);
            }
            Unicode('\x7f') if self.cursor < old_len => {
                self.text.remove(self.cursor);
            }
            RawKey(ArrowLeft) => {
                self.cursor = self.text.floor_char_boundary(self.cursor.saturating_sub(1))
            }
            RawKey(ArrowRight) => {
                self.cursor = self.text.ceil_char_boundary((self.cursor + 1).min(old_len))
            }
            RawKey(ArrowUp | ArrowDown | Home | End | PageUp | PageDown) => {
                let (row, col) = self.location();
                match key {
                    RawKey(ArrowUp) => self.jump(row.saturating_sub(1), col),
                    RawKey(ArrowDown) => self.jump(row + 1, col),
                    RawKey(Home) => self.jump(row, 0),
                    RawKey(End) => self.jump(row, COLUMNS),
                    RawKey(PageUp) => self.jump(row.saturating_sub(ROWS), col),
                    _ => {
                        let last = self.rows().count() - 1;
                        self.jump((row + ROWS).min(last), col);
                    }
                }
            }
            _ => {}
        }
        if old_len != self.text.len() {
            self.dirty = true;
        }
    }

    pub fn click(&mut self, r: Rect, x: i32, y: i32) {
        if y >= r.y + r.h - 45 && x > r.x + r.w - 157 {
            self.save();
            return;
        }
        if (r.y + 55..r.y + 55 + ROWS as i32 * 22).contains(&y) {
            let first = (self.location().0 + 1).saturating_sub(ROWS);
            let row = first + ((y - r.y - 55) / 22) as usize;
            let col = (x - r.x - 20).max(0) as usize / 9;
            if row >= self.rows().count() {
                self.cursor = self.text.len();
            } else {
                self.jump(row, col);
            }
        }
    }

    pub fn draw(&self, c: &mut Canvas, r: Rect, accent: u32, focus: bool) {
        let (row, col) = self.location();
        let first = (row + 1).saturating_sub(ROWS);
        let x = r.x + 24;
        if self.text.is_empty() {
            c.text(
                x + 5,
                r.y + 73,
                if self.ua {
                    "Почніть писати..."
                } else {
                    "Start typing..."
                },
                &MONO,
                MUTED,
            );
        }
        for (i, (_, s)) in self.rows().skip(first).take(ROWS).enumerate() {
            let y = r.y + 73 + i as i32 * 22;
            c.text(x, y, s, &MONO, WHITE);
            if focus && first + i == row {
                c.fill(rect(x + col as i32 * 9, y - 14, 2, 18), accent);
            }
        }
        let y = r.y + r.h - 17;
        c.fill(rect(r.x + 1, y - 29, r.w - 2, 1), DIM);
        let msg = if self.failed {
            "Save failed"
        } else if self.store.is_none() {
            "RAM only"
        } else if self.dirty {
            "Unsaved"
        } else {
            "Saved"
        };
        let label = format!("{}    /    {} of {} bytes", msg, self.text.len(), LIMIT);
        c.text(
            x,
            y,
            &label,
            &SMALL,
            if self.failed || self.text.len() == LIMIT {
                PINK
            } else {
                MUTED
            },
        );
        if self.store.is_some() {
            c.round(rect(r.x + r.w - 143, y - 22, 127, 30), 8, accent);
            c.center(r.x + r.w - 80, y - 2, "Save   Ctrl + S", &SMALL, PANEL);
        }
    }
}

#[test_case]
fn edit_across_wrap_and_newline() {
    let mut note = Editor::default();
    for _ in 0..COLUMNS {
        note.key(Unicode('a'));
    }
    assert_eq!(note.location(), (1, 0));
    note.key(Unicode('\n'));
    note.key(Unicode('b'));
    note.key(RawKey(ArrowUp));
    assert_eq!(note.location(), (1, 0));
    note.key(Unicode('\x08'));
    assert_eq!(note.location(), (0, COLUMNS - 1));
    note.key(RawKey(ArrowDown));
    assert_eq!(note.location(), (1, 1));
}
#[cfg(test)]
impl Editor {
    pub fn contents(&self) -> &str {
        &self.text
    }
}
