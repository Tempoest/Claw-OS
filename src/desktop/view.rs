use super::*;
use alloc::format;
use claw_os::allocator::{HEAP_SIZE, heap_used};
use x86_64::instructions::port::Port;

fn clock() -> String {
    fn read(n: u8) -> u8 {
        unsafe {
            Port::<u8>::new(0x70).write(n);
            Port::<u8>::new(0x71).read()
        }
    }
    for _ in 0..3 {
        if read(10) & 128 != 0 {
            continue;
        }
        let mode = read(11);
        let convert = |b: u8| {
            if mode & 4 != 0 {
                b
            } else {
                b / 16 * 10 + b % 16
            }
        };
        let minute = read(2);
        let hour = read(4);
        let day = convert(read(7));
        let month = convert(read(8));
        if minute != read(2) || read(10) & 128 != 0 {
            continue;
        }
        let mut h = convert(hour & 127);
        if mode & 2 == 0 {
            h = h % 12 + if hour & 128 != 0 { 12 } else { 0 };
        }
        let months = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        if (1..=12).contains(&month) && h < 24 && convert(minute) < 60 {
            return format!(
                "{} {:02}    /    {:02}:{:02}",
                months[month as usize - 1],
                day,
                h,
                convert(minute)
            );
        }
    }
    "--:--".into()
}

fn shadow(c: &mut Canvas, r: Rect) {
    for n in 1..16 {
        let a = (17 - n) * 3;
        for x in r.x + 8..r.x + r.w - 8 {
            c.blend(x, r.y + r.h + n - 1, 0, a);
        }
        for y in r.y + 14..r.y + r.h - 8 {
            c.blend(r.x - n, y, 0, a / 2);
            c.blend(r.x + r.w + n - 1, y, 0, a / 2);
        }
    }
}

fn cross(c: &mut Canvas, x: i32, y: i32, color: u32) {
    for i in 0..2 {
        c.line(x - 4 + i, y - 4, x + 4 + i, y + 4, color);
        c.line(x - 4 + i, y + 4, x + 4 + i, y - 4, color);
    }
}

fn sliders(c: &mut Canvas, x: i32, y: i32, color: u32, bg: u32) {
    for (dy, dx) in [(-7, -3), (0, 5), (7, -4)] {
        c.round(rect(x - 10, y + dy - 1, 20, 2), 1, color);
        c.dot(x + dx, y + dy, 4, bg);
        c.dot(x + dx, y + dy, 3, color);
    }
}

fn prompt(c: &mut Canvas, x: i32, y: i32, color: u32) {
    for s in 0..3 {
        c.line(x + s, y - 6, x + 6 + s, y, color);
        c.line(x + 6 + s, y, x + s, y + 6, color);
    }
    c.round(rect(x + 10, y + 5, 9, 2), 1, color);
}

fn icon(c: &mut Canvas, x: i32, y: i32, app: Option<App>) {
    let area = rect(x - 21, y - 21, 42, 42);
    match app {
        None => {
            for i in -1..=1 {
                for j in -1..=1 {
                    c.round(
                        rect(x + i * 12 - 4, y + j * 12 - 4, 8, 8),
                        3,
                        mix(MINT, LILAC, 128 + (i + j) * 60),
                    );
                }
            }
        }
        Some(Terminal) => {
            c.frame(area, 11, 0x64678b, 0x24283e);
            c.fill(rect(x - 17, y - 11, 34, 1), 0x494e68);
            for (i, col) in [PINK, PEACH, MINT].iter().enumerate() {
                c.dot(x - 11 + i as i32 * 6, y - 15, 2, *col);
            }
            prompt(c, x - 10, y + 4, MINT);
        }
        Some(Notes) => {
            c.round(rect(x - 18, y - 21, 36, 42), 7, 0xffdb94);
            c.round(rect(x - 18, y - 21, 36, 11), 6, 0xff976d);
            c.fill(rect(x - 18, y - 15, 36, 6), 0xff976d);
            for dx in [-9, 0, 9] {
                c.round(rect(x + dx - 2, y - 22, 4, 8), 2, 0xfff0ce);
            }
            for i in 0..3 {
                c.round(
                    rect(x - 11, y - 4 + i * 7, if i == 2 { 14 } else { 22 }, 2),
                    1,
                    0xb35e56,
                );
            }
        }
        Some(Calculator) => {
            c.round(rect(x - 18, y - 21, 36, 42), 8, SKY);
            c.round(rect(x - 12, y - 15, 24, 9), 3, 0x224575);
            for i in -1..=1 {
                for j in 0..3 {
                    c.dot(
                        x + i * 9,
                        y + 1 + j * 7,
                        3,
                        if i == 1 { WHITE } else { 0x366398 },
                    );
                }
            }
        }
        Some(Guide) => {
            c.round(rect(x - 20, y - 16, 40, 33), 8, PINK);
            for i in -2..=2 {
                for j in 0..2 {
                    c.round(rect(x + i * 6 - 2, y + j * 7 - 9, 4, 5), 1, 0x733559);
                }
            }
            c.round(rect(x - 10, y + 6, 20, 4), 2, 0x733559);
        }
        Some(Settings) => {
            c.round(area, 12, LILAC);
            sliders(c, x, y, 0x382a64, LILAC);
        }
    }
}

impl Desktop {
    pub(super) fn draw(&self, c: &mut Canvas, sec: u64) {
        let accent = COLORS[self.accent];
        c.fill(rect(0, 0, WIDTH, 44), 0x10121e);
        c.fill(rect(0, 43, WIDTH, 1), 0x2a2a3d);
        // Three claw marks.
        for i in 0..3 {
            for j in 0..5 {
                c.line(
                    21 + 8 * i + j,
                    31,
                    28 + 8 * i + j,
                    12,
                    mix(MINT, accent, 115 * i),
                );
            }
        }
        c.text(57, 27, "Claw OS", &UI, WHITE);
        c.fill(rect(134, 11, 1, 21), DIM);
        for i in 0..3 {
            let x = 163 + i * 38;
            let active = i as usize == self.current;
            if active {
                c.round(rect(x - 16, 9, 32, 25), 11, accent);
            } else if !self.workspaces[i as usize].stack.is_empty() {
                c.dot(x, 35, 2, accent);
            }
            c.center(
                x,
                27,
                ["1", "2", "3"][i as usize],
                &SMALL,
                if active { PANEL } else { MUTED },
            );
        }
        c.fill(rect(270, 11, 1, 21), DIM);
        c.text(
            291,
            27,
            self.ws().focus().map_or("Desktop", App::name),
            &SMALL,
            MUTED,
        );
        c.center(640, 27, &clock(), &UI, WHITE);
        c.dot(980, 22, 4, MINT);
        c.text(
            993,
            27,
            &format!(
                "Up {:02}:{:02}:{:02}",
                sec / 3600,
                sec % 3600 / 60,
                sec % 60
            ),
            &SMALL,
            WHITE,
        );
        c.round(rect(1108, 10, 37, 23), 6, TILE);
        let ua = self.note.ua && self.ws().focus() == Some(Notes) && self.launcher.is_none();
        c.center(
            1127,
            27,
            if ua { "UA" } else { "US" },
            &SMALL,
            if ua { accent } else { MUTED },
        );
        if self.settings {
            c.round(rect(1173, 6, 40, 31), 10, TILE);
        }
        sliders(
            c,
            1193,
            22,
            accent,
            if self.settings { TILE } else { 0x10121e },
        );
        c.dot(1247, 23, 10, PINK);
        c.dot(1247, 23, 8, 0x10121e);
        c.fill(rect(1242, 11, 10, 7), 0x10121e);
        c.round(rect(1246, 10, 2, 11), 1, PINK);

        for &app in &self.ws().stack {
            let r = self.ws().bounds(app);
            let active = self.ws().focus() == Some(app);
            shadow(c, r);
            c.frame(r, 17, if active { accent } else { DIM }, 0x111420);
            c.round(rect(r.x + 1, r.y + 1, r.w - 2, 42), 16, 0x1d2031);
            c.fill(rect(r.x + 1, r.y + 22, r.w - 2, 20), 0x1d2031);
            if app == Terminal {
                prompt(c, r.x + 20, r.y + 20, MINT);
            }
            c.text(
                r.x + if app == Terminal { 52 } else { 20 },
                r.y + 27,
                app.name(),
                &UI,
                WHITE,
            );
            if app == Notes {
                c.text(r.x + 90, r.y + 27, "Alt + U   /   US - UA", &SMALL, MUTED);
            }
            c.dot(r.x + r.w - 23, r.y + 22, 11, DIM);
            cross(c, r.x + r.w - 24, r.y + 22, MUTED);
            match app {
                Terminal => terminal(
                    c,
                    r,
                    &self.ws().terminal,
                    accent,
                    active && self.launcher.is_none() && !self.power,
                ),
                Guide => guide(c, r, accent),
                Calculator => self.ws().calculator.draw(c, r, accent),
                Notes => self.note.draw(
                    c,
                    r,
                    accent,
                    active && self.launcher.is_none() && !self.power,
                ),
                _ => {}
            }
        }
        if self.settings {
            self.quick_settings(c);
        }
        self.dock(c);
        if let Some(l) = &self.launcher {
            launcher(c, l, accent);
        }
        if self.power {
            c.frame(POWER, 19, accent, PANEL);
            c.center(640, 346, "End this session?", &HEADING, WHITE);
            c.center(
                640,
                378,
                "Unsaved work will be lost. Esc to cancel.",
                &SMALL,
                MUTED,
            );
            for (x, label, col) in [(478, "R   Restart", TILE), (651, "S   Shut down", PINK)] {
                c.round(rect(x, 406, 151, 43), 11, col);
                c.center(
                    x + 76,
                    433,
                    label,
                    &UI,
                    if col == TILE { WHITE } else { PANEL },
                );
            }
        }
    }

    fn dock(&self, c: &mut Canvas) {
        let accent = COLORS[self.accent];
        let (x, y) = self.pointer;
        shadow(c, DOCK);
        c.frame(DOCK, 24, DIM, PANEL);
        for i in 0..6 {
            let cx = DOCK.x + 43 + i * 66;
            let app = if i == 0 {
                None
            } else {
                Some(APPS[i as usize - 1])
            };
            if DOCK.hit(x, y) && (x - cx).abs() < 33 && !self.power && self.launcher.is_none() {
                c.round(rect(cx - 29, 711, 58, 60), 15, TILE);
                let name = app.map_or("Launcher", App::name);
                let w = SMALL.width(name) + 26;
                c.frame(rect(cx - w / 2, 660, w, 33), 10, DIM, PANEL);
                c.center(cx, 682, name, &SMALL, WHITE);
            }
            icon(c, cx, 741, app);
            let running = match app {
                Some(Settings) => self.settings,
                Some(a) => self.ws().stack.contains(&a),
                None => self.launcher.is_some(),
            };
            if running {
                c.round(rect(cx - 6, 770, 12, 3), 2, accent);
            }
        }
    }

    fn quick_settings(&self, c: &mut Canvas) {
        let (x, y) = (SETTINGS.x, SETTINGS.y);
        let accent = COLORS[self.accent];
        shadow(c, SETTINGS);
        c.frame(SETTINGS, 17, DIM, PANEL);
        c.text(x + 20, y + 31, "Quick settings", &UI, WHITE);
        cross(c, x + 285, y + 25, MUTED);
        c.fill(rect(x + 20, y + 47, 270, 1), DIM);
        c.text(x + 20, y + 77, "Accent", &SMALL, WHITE);
        c.text(x + 79, y + 77, "Alt+C", &SMALL, MUTED);
        for (i, &col) in COLORS.iter().enumerate() {
            let cx = x + 150 + i as i32 * 32;
            if i == self.accent {
                c.dot(cx, y + 72, 14, col);
                c.dot(cx, y + 72, 12, PANEL);
            }
            c.dot(cx, y + 72, 9, col);
        }
        c.round(rect(x + 16, y + 98, 278, 41), 11, TILE);
        c.text(x + 29, y + 124, "Planets", &SMALL, WHITE);
        c.text(x + 91, y + 124, "Alt+P", &SMALL, MUTED);
        c.round(
            rect(x + 241, y + 108, 40, 21),
            11,
            if self.planets { accent } else { DIM },
        );
        c.dot(
            x + if self.planets { 270 } else { 252 },
            y + 119,
            7,
            if self.planets { PANEL } else { MUTED },
        );
        c.text(x + 20, y + 171, "Kernel heap", &SMALL, MUTED);
        let used = heap_used();
        let data = format!("{} / {} KiB", used.div_ceil(1024), HEAP_SIZE / 1024);
        c.text(x + 290 - SMALL.width(&data), y + 171, &data, &SMALL, WHITE);
        c.round(rect(x + 20, y + 185, 270, 7), 4, TILE);
        c.round(
            rect(x + 20, y + 185, (270 * used).div_ceil(HEAP_SIZE) as i32, 7),
            4,
            accent,
        );
    }
}

fn launcher(c: &mut Canvas, l: &Launcher, accent: u32) {
    let (x, y) = (LAUNCHER.x, LAUNCHER.y);
    shadow(c, LAUNCHER);
    c.frame(LAUNCHER, 21, accent, PANEL);
    c.round(rect(x + 14, y + 14, 400, 48), 12, TILE);
    c.dot(x + 38, y + 36, 9, accent);
    c.dot(x + 38, y + 36, 7, TILE);
    for n in 0..3 {
        c.line(x + 43 + n, y + 42, x + 49 + n, y + 48, accent);
    }
    if l.query.is_empty() {
        c.text(x + 64, y + 43, "Find an app", &UI, MUTED);
    } else {
        c.text(x + 64, y + 43, &l.query, &UI, WHITE);
    }
    c.text(x + 368, y + 43, "Esc", &SMALL, MUTED);
    if l.matches().next().is_none() {
        c.center(640, y + 212, "No matching apps", &UI, MUTED);
    }
    for (index, app) in l.matches().enumerate() {
        let top = y + 74 + index as i32 * 62;
        if index == l.selected {
            c.round(rect(x + 14, top, 400, 60), 12, mix(PANEL, accent, 54));
        }
        icon(c, x + 48, top + 30, Some(app));
        c.text(x + 88, top + 35, app.name(), &UI, WHITE);
        c.center(
            x + 380,
            top + 35,
            ["F2", "F3", "F4", "F5", "F6"][app as usize],
            &SMALL,
            MUTED,
        );
    }
}

fn guide(c: &mut Canvas, r: Rect, accent: u32) {
    c.text(r.x + 27, r.y + 87, "Keyboard shortcuts", &HEADING, WHITE);
    for (i, (keys, action)) in [
        ("F1  /  Alt + Space", "Search apps"),
        ("F2  /  F3  /  F4", "Terminal, notes, calculator"),
        ("F5  /  F6", "Shortcuts, quick settings"),
        ("Alt + 1 / 2 / 3", "Switch workspace"),
        ("Tab  /  Alt + Tab", "Focus next window"),
        ("Alt + Left / Right", "Snap window to a side"),
        ("Alt + Q  /  Esc", "Close window or dismiss menu"),
        ("Up / Down", "Browse command history"),
        ("Ctrl + L", "Clear terminal"),
        ("F12", "Power menu"),
    ]
    .iter()
    .enumerate()
    {
        let y = r.y + 125 + i as i32 * 32;
        c.text(r.x + 27, y, keys, &UI, accent);
        c.text(r.x + 223, y, action, &UI, WHITE);
    }
}

fn crab(c: &mut Canvas, x: i32, y: i32) {
    // Each half is mirrored around the centre of the shell.
    for (row, line) in [
        "  +         ",
        " ++  +      ",
        " +++ +   ++ ",
        " +++++   +# ",
        "  ###  +++++",
        "   # #++++++",
        "    ##++ ###",
        "  ##+++  ###",
        " #  #+++++++",
        "  ## #######",
        " #  ** *****",
        "   *  *     ",
        "  *    *    ",
    ]
    .iter()
    .enumerate()
    {
        for (i, pixel) in line.bytes().enumerate() {
            let color = match pixel {
                b'+' => 0xffb378,
                b'#' => 0xff775e,
                b'*' => 0xe34e66,
                _ => continue,
            };
            for dx in [i as i32 - 12, 11 - i as i32] {
                c.fill(rect(x + dx * 7, y + row as i32 * 7, 7, 7), color);
            }
        }
    }
}

fn terminal(c: &mut Canvas, r: Rect, shell: &Shell, accent: u32, focused: bool) {
    let x = r.x + 24;
    let bottom = r.y + r.h - 27;
    let cols = (r.w - 48) as usize / 9;
    let mut y = bottom - 25;
    for line in shell.lines.iter().rev().skip(shell.scroll) {
        let bytes = if line.is_empty() {
            b" " as &[u8]
        } else {
            line.as_bytes()
        };
        let color = if line.starts_with("> ") {
            MINT
        } else if line.starts_with("Unknown") {
            PINK
        } else {
            WHITE
        };
        for chunk in bytes.chunks(cols).rev() {
            if y < r.y + 67 {
                break;
            }
            c.text(
                x,
                y,
                core::str::from_utf8(chunk).unwrap_or("?"),
                &MONO,
                color,
            );
            y -= 22;
        }
    }
    if !shell.cleared && y >= r.y + 67 {
        c.text(x, y, "Type ", &MONO, MUTED);
        c.text(x + 45, y, "help", &MONO, MINT);
        c.text(x + 81, y, " for commands or press ", &MONO, MUTED);
        c.text(x + 288, y, "F1", &MONO, accent);
        c.text(x + 306, y, " to find apps.", &MONO, MUTED);
        if y >= r.y + 277 {
            let top = y - 212;
            crab(c, x + 97, top + 40);
            c.text(x + 237, top + 20, "claw", &MONO, MINT);
            c.text(x + 273, top + 20, "@claw-os", &MONO, WHITE);
            c.fill(rect(x + 237, top + 32, 232, 1), DIM);
            for (i, (k, v)) in [
                ("OS", concat!("Claw OS ", env!("CARGO_PKG_VERSION"))),
                ("Kernel", "Rust x86_64"),
                ("Display", "1280 x 800"),
                ("Shell", "claw"),
            ]
            .iter()
            .enumerate()
            {
                let base = top + 57 + i as i32 * 24;
                c.text(x + 237, base, k, &MONO, accent);
                c.text(x + 324, base, v, &MONO, WHITE);
            }
            for (i, color) in [PINK, PEACH, 0xffe6a8, MINT, SKY, LILAC, 0xf593d4]
                .iter()
                .enumerate()
            {
                c.round(rect(x + 237 + i as i32 * 33, top + 152, 28, 21), 4, *color);
            }
        }
    }
    if shell.scroll > 0 {
        c.text(x, bottom, "PgDn to return to the prompt", &MONO, accent);
        return;
    }
    let (line, cursor) = shell.visible_input(cols - 4);
    c.text(x, bottom, "~", &MONO, SKY);
    c.text(x + 18, bottom, ">", &MONO, MINT);
    c.text(x + 36, bottom, line, &MONO, WHITE);
    if focused {
        c.fill(rect(x + 36 + cursor as i32 * 9, bottom - 14, 3, 18), accent);
    }
}
