mod calculator;
mod display;
mod notes;
mod paint;
mod storage;
mod view;
mod wallpaper;

use alloc::{string::String, vec::Vec};
use claw_os::{
    input::{self, Event},
    interrupts::ticks,
    serial_println,
    shell::{self, Shell},
};
use paint::*;
use pc_keyboard::{
    DecodedKey::{self, RawKey, Unicode},
    KeyCode::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, F1, F2, F3, F4, F5, F6, F12, LWin, RWin},
};
use spin::Mutex;
use x86_64::{VirtAddr, structures::paging::Translate};

#[cfg(not(test))]
pub(crate) use display::leave_graphics;

// Keep the two large surfaces in zero-initialized memory, off the stack and heap.
static FRAME: Mutex<Canvas> = Mutex::new(Canvas([0; PIXELS]));
static BACKGROUND: Mutex<Canvas> = Mutex::new(Canvas([0; PIXELS]));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum App {
    Terminal,
    Notes,
    Calculator,
    Guide,
    Settings,
}
use App::*;
const APPS: [App; 5] = [Terminal, Notes, Calculator, Guide, Settings];
const COLORS: [u32; 5] = [LILAC, MINT, SKY, PEACH, PINK];
const SETTINGS: Rect = rect(949, 61, 310, 217);
const LAUNCHER: Rect = rect(426, 168, 428, 401);
const DOCK: Rect = rect(432, 705, 416, 76);
const POWER: Rect = rect(457, 302, 366, 172);

impl App {
    fn name(self) -> &'static str {
        match self {
            Terminal => "Terminal",
            Notes => "Notes",
            Calculator => "Calculator",
            Guide => "Shortcuts",
            Settings => "Quick settings",
        }
    }
    fn bounds(self) -> Rect {
        match self {
            Terminal => rect(58, 156, 566, 388),
            Notes => rect(651, 177, 562, 412),
            Calculator => rect(724, 162, 326, 430),
            Guide => rect(377, 153, 526, 450),
            Settings => SETTINGS,
        }
    }
}

#[derive(Default)]
struct Workspace {
    stack: Vec<App>,
    positions: [Option<Rect>; 4],
    terminal: Shell,
    calculator: calculator::Calc,
}

impl Workspace {
    fn focus(&self) -> Option<App> {
        self.stack.last().copied()
    }
    fn bounds(&self, app: App) -> Rect {
        self.positions[app as usize].unwrap_or_else(|| app.bounds())
    }
    fn open(&mut self, app: App) {
        self.stack.retain(|a| *a != app);
        self.stack.push(app);
    }
}

#[derive(Default)]
struct Launcher {
    query: String,
    selected: usize,
}
impl Launcher {
    fn matches(&self) -> impl Iterator<Item = App> + '_ {
        APPS.into_iter()
            .filter(|a| a.name().to_ascii_lowercase().contains(&self.query))
    }
    fn key(&mut self, key: DecodedKey) -> Option<App> {
        let n = self.matches().count().max(1);
        match key {
            RawKey(ArrowUp) => self.selected = (self.selected + n - 1) % n,
            RawKey(ArrowDown) | Unicode('\t') => self.selected = (self.selected + 1) % n,
            Unicode('\n' | '\r') => return self.matches().nth(self.selected),
            Unicode('\x08') => {
                self.query.pop();
                self.selected = 0;
            }
            Unicode(c @ ' '..='~') if self.query.len() < 30 => {
                self.query.push(c.to_ascii_lowercase());
                self.selected = 0;
            }
            _ => {}
        }
        None
    }
}

struct Desktop {
    note: notes::Editor,
    workspaces: [Workspace; 3],
    current: usize,
    settings: bool,
    launcher: Option<Launcher>,
    power: bool,
    accent: usize,
    planets: bool,
    pointer: (i32, i32),
    pressed: bool,
    drag: Option<(App, i32, i32)>,
}

impl Default for Desktop {
    fn default() -> Self {
        let mut workspaces: [Workspace; 3] = Default::default();
        workspaces[0].open(Terminal);
        Self {
            note: notes::Editor::default(),
            workspaces,
            current: 0,
            settings: true,
            launcher: None,
            power: false,
            accent: 0,
            planets: true,
            pointer: (643, 584),
            pressed: false,
            drag: None,
        }
    }
}

impl Desktop {
    fn ws(&self) -> &Workspace {
        &self.workspaces[self.current]
    }
    fn ws_mut(&mut self) -> &mut Workspace {
        &mut self.workspaces[self.current]
    }

    fn open(&mut self, app: App) {
        self.drag = None;
        self.power = false;
        self.launcher = None;
        if app == Settings {
            self.settings = true;
        } else {
            self.settings = false;
            self.ws_mut().open(app);
        }
    }

    fn switch(&mut self, i: usize) {
        self.current = i;
        self.settings = false;
        self.launcher = None;
        self.drag = None;
    }

    fn toggle_launcher(&mut self) {
        self.drag = None;
        self.launcher = if self.launcher.is_none() {
            Some(Launcher::default())
        } else {
            None
        };
    }

    fn key(&mut self, key: DecodedKey, alt: bool) {
        if self.power {
            match key {
                Unicode('\x1b') => self.power = false,
                Unicode('r' | 'R') => shell::power(true),
                Unicode('s' | 'S') => shell::power(false),
                _ => {}
            }
            return;
        }
        if alt {
            match key {
                Unicode(' ' | 'd' | 'D') => self.toggle_launcher(),
                Unicode('c' | 'C') if self.settings => {
                    self.accent = (self.accent + 1) % COLORS.len()
                }
                Unicode('p' | 'P') if self.settings => self.planets = !self.planets,
                Unicode(n @ '1'..='3') => self.switch(n as usize - '1' as usize),
                Unicode('\n') => self.open(Terminal),
                Unicode('u' | 'U') if self.ws().focus() == Some(Notes) => {
                    self.note.ua = !self.note.ua
                }
                Unicode('q' | 'Q') => {
                    self.ws_mut().stack.pop();
                    self.drag = None;
                }
                Unicode('\t') if self.ws().stack.len() > 1 => self.ws_mut().stack.rotate_right(1),
                RawKey(ArrowLeft | ArrowRight) => self.snap(key == RawKey(ArrowRight)),
                _ => {}
            }
            return;
        }
        match key {
            RawKey(F1 | LWin | RWin) => self.toggle_launcher(),
            RawKey(F2) => self.open(Terminal),
            RawKey(F3) => self.open(Notes),
            RawKey(F4) => self.open(Calculator),
            RawKey(F5) => self.open(Guide),
            RawKey(F6) => {
                self.launcher = None;
                self.settings = !self.settings;
            }
            RawKey(F12) => {
                self.launcher = None;
                self.power = true;
            }
            Unicode('\x1b') => {
                if self.launcher.take().is_none() {
                    if self.settings {
                        self.settings = false;
                    } else {
                        self.ws_mut().stack.pop();
                    }
                }
                self.drag = None;
            }
            _ if self.launcher.is_some() => {
                if let Some(app) = self.launcher.as_mut().unwrap().key(key) {
                    self.open(app);
                }
            }
            Unicode('\t') if self.ws().stack.len() > 1 => self.ws_mut().stack.rotate_right(1),
            _ => match self.ws().focus() {
                Some(Terminal) => self.ws_mut().terminal.key(key),
                Some(Notes) => self.note.key(key),
                Some(Calculator) => {
                    if let Unicode(c) = key {
                        self.ws_mut().calculator.key(c);
                    }
                }
                None => {
                    if let Unicode(' '..='~') = key {
                        self.toggle_launcher();
                        self.key(key, false);
                    }
                }
                _ => {}
            },
        }
    }

    fn snap(&mut self, right: bool) {
        if let Some(app) = self.ws().focus() {
            let mut r = self.ws().bounds(app);
            r.x = if right { WIDTH - 24 - r.w } else { 24 };
            r.y = 380 - r.h / 2;
            self.ws_mut().positions[app as usize] = Some(r);
            self.settings = false;
            self.drag = None;
        }
    }

    fn click(&mut self, x: i32, y: i32) {
        if self.power {
            if rect(478, 406, 151, 43).hit(x, y) {
                shell::power(true);
            }
            if rect(651, 406, 151, 43).hit(x, y) {
                shell::power(false);
            }
            self.power = false;
            return;
        }
        if let Some(l) = &self.launcher {
            if LAUNCHER.hit(x, y) && y >= LAUNCHER.y + 74 {
                let app = l.matches().nth(((y - LAUNCHER.y - 74) / 62) as usize);
                if let Some(app) = app {
                    self.open(app);
                }
                return;
            }
            if LAUNCHER.hit(x, y) {
                return;
            }
            self.launcher = None;
            return;
        }
        if y < 44 {
            match x {
                0..=133 => self.toggle_launcher(),
                144..=257 => self.switch(((x - 144) / 38) as usize),
                1108..=1145 if self.ws().focus() == Some(Notes) => self.note.ua = !self.note.ua,
                1166..=1226 => self.settings = !self.settings,
                1227.. => self.power = true,
                _ => {}
            }
            return;
        }
        if DOCK.hit(x, y) {
            match (x - DOCK.x - 10) / 66 {
                0 => self.toggle_launcher(),
                5 => self.settings = !self.settings,
                n @ 1..=4 => self.open(APPS[n as usize - 1]),
                _ => {}
            }
            return;
        }
        if self.settings {
            if SETTINGS.hit(x, y) {
                let (u, v) = (x - SETTINGS.x, y - SETTINGS.y);
                if u > 265 && v < 45 {
                    self.settings = false;
                }
                if (55..=88).contains(&v) && (134..294).contains(&u) {
                    self.accent = ((u - 134) / 32) as usize;
                }
                if (98..=140).contains(&v) {
                    self.planets = !self.planets;
                }
                return;
            }
            self.settings = false;
        }
        for i in (0..self.ws().stack.len()).rev() {
            let app = self.ws().stack[i];
            let r = self.ws().bounds(app);
            if !r.hit(x, y) {
                continue;
            }
            if y < r.y + 43 && x >= r.x + r.w - 43 {
                self.ws_mut().stack.remove(i);
                return;
            }
            self.ws_mut().open(app);
            if y < r.y + 43 {
                self.drag = Some((app, x - r.x, y - r.y));
            } else if app == Notes {
                self.note.click(r, x, y);
            } else if app == Calculator {
                self.ws_mut().calculator.click(r, x, y);
            }
            return;
        }
    }

    fn event(&mut self, ev: Event) -> bool {
        match ev {
            Event::Pointer { dx, dy, down } => {
                let x = (self.pointer.0 + dx).clamp(0, WIDTH - 1);
                let y = (self.pointer.1 + dy).clamp(0, HEIGHT - 1);
                let hover = DOCK.hit(x, y) || DOCK.hit(self.pointer.0, self.pointer.1);
                self.pointer = (x, y);
                let click = down && !self.pressed;
                self.pressed = down;
                if click {
                    self.click(x, y);
                }
                if !down {
                    self.drag = None;
                }
                if let Some((app, ox, oy)) = self.drag {
                    let mut r = self.ws().bounds(app);
                    r.x = (x - ox).clamp(0, WIDTH - r.w);
                    r.y = (y - oy).clamp(48, DOCK.y - r.h - 5);
                    self.ws_mut().positions[app as usize] = Some(r);
                    return true;
                }
                return click || hover;
            }
            Event::Key(k) => self.key(k, false),
            Event::Alt(k) => self.key(k, true),
            Event::Overflow => {
                self.drag = None;
                self.pressed = false;
                self.open(Terminal);
                self.ws_mut()
                    .terminal
                    .log("Input queue full. Please retype.".into());
            }
        }
        true
    }
}

pub fn start(mapper: &impl Translate, offset: VirtAddr) {
    let Some(mut screen) = display::Display::open(mapper, offset) else {
        serial_println!("VGA console");
        return;
    };
    let mouse = input::enable_mouse();
    let mut canvas = FRAME.lock();
    let mut background = BACKGROUND.lock();
    let mut desktop = Desktop {
        note: notes::Editor::load(),
        ..Default::default()
    };
    let mut input = input::Input::default();
    let mut planets = None;
    let mut last_second = u64::MAX;
    let mut dirty = true;
    loop {
        let old = desktop.pointer;
        // Bound each batch so a held key or moving mouse cannot starve the renderer.
        for _ in 0..128 {
            let Some(event) = input.poll() else {
                break;
            };
            dirty |= desktop.event(event);
        }
        let (x, y) = desktop.pointer;
        if planets != Some(desktop.planets) {
            wallpaper::draw(&mut background, desktop.planets);
            planets = Some(desktop.planets);
        }
        let seconds = ticks() / 1000;
        if dirty || seconds != last_second {
            canvas.0.copy_from_slice(&background.0);
            desktop.draw(&mut canvas, seconds);
            screen.present(&canvas.0);
            if mouse {
                screen.cursor(x, y, None);
            }
            if last_second == u64::MAX {
                serial_println!("desktop ready mouse={}", mouse);
            }
            last_second = seconds;
            dirty = false;
        } else if old != (x, y) {
            screen.cursor(old.0, old.1, Some(&canvas.0));
            screen.cursor(x, y, None);
        }
        x86_64::instructions::hlt();
    }
}

#[test_case]
fn ukrainian_note_input() {
    let mut desktop = Desktop::default();
    desktop.open(Notes);
    desktop.key(Unicode('u'), true);
    for c in "Ghbd,sn".chars() {
        desktop.key(Unicode(c), false);
    }
    desktop.key(RawKey(ArrowLeft), false);
    desktop.key(RawKey(ArrowLeft), false);
    desktop.key(Unicode('\x08'), false);
    assert_eq!(desktop.note.contents(), "Привіт");
}

#[test_case]
fn workspace_input_and_snap() {
    let mut desk = Desktop::default();
    desk.key(Unicode('a'), false);
    desk.key(Unicode('2'), true);
    assert_eq!(desk.ws().focus(), None);
    desk.key(RawKey(F2), false);
    assert!(desk.ws().terminal.input.is_empty());
    desk.key(RawKey(F4), false);
    desk.key(Unicode('\t'), true);
    assert_eq!(desk.ws().focus(), Some(Terminal));
    desk.key(RawKey(ArrowRight), true);
    assert_eq!(
        desk.ws().bounds(Terminal).x,
        WIDTH - 24 - Terminal.bounds().w
    );
    desk.key(Unicode('1'), true);
    assert_eq!(desk.ws().terminal.input, "a");
    assert_eq!(desk.ws().bounds(Terminal), Terminal.bounds());
}

#[test_case]
fn simultaneous_full_sessions_fit_heap() {
    let mut desk = Desktop::default();
    for ws in &mut desk.workspaces {
        for i in 0..70 {
            for _ in 0..127 {
                ws.terminal.key(Unicode('z'));
            }
            ws.terminal.key(Unicode((b'a' + i % 26) as char));
            ws.terminal.key(Unicode('\n'));
        }
        for ch in "history\n".chars() {
            ws.terminal.key(Unicode(ch));
        }
    }
    for _ in 0..storage::LIMIT {
        desk.note.key(Unicode('n'));
    }
    assert_eq!(desk.note.contents().len(), storage::LIMIT);
    let mut frame = FRAME.lock();
    desk.draw(&mut frame, 1);
    assert!(claw_os::allocator::heap_used() < claw_os::allocator::HEAP_SIZE);
}

#[test_case]
fn change_wallpaper_and_accent() {
    let mut desk = Desktop::default();
    desk.click(SETTINGS.x + 182, SETTINGS.y + 72);
    assert_eq!(COLORS[desk.accent], MINT);
    desk.click(SETTINGS.x + 200, SETTINGS.y + 120);
    assert!(!desk.planets);
}

#[test_case]
fn keyboard_controls_without_a_mouse() {
    let mut desk = Desktop::default();
    desk.key(Unicode('c'), true);
    assert_eq!(desk.accent, 1);
    desk.key(Unicode('p'), true);
    assert!(!desk.planets);
    desk.key(RawKey(F3), false);
    desk.key(Unicode('\t'), false);
    assert_eq!(desk.ws().focus(), Some(Terminal));
    desk.key(RawKey(F1), false);
    desk.key(Unicode('\t'), false);
    desk.key(Unicode('\n'), false);
    assert_eq!(desk.ws().focus(), Some(Notes));
}
