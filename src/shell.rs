use crate::{
    allocator,
    input::{Event, Input},
    interrupts, vga_buffer,
};
use alloc::{
    collections::VecDeque,
    format,
    string::{String, ToString},
};
use pc_keyboard::{
    DecodedKey::{self, RawKey, Unicode},
    KeyCode::*,
};
use x86_64::instructions::port::Port;

const MAX_LINE: usize = 128;
const MAX_HISTORY: usize = 16;
const MAX_LOG: usize = 64;

#[derive(Default)]
pub struct Shell {
    pub lines: VecDeque<String>,
    pub input: String,
    pub cursor: usize,
    pub scroll: usize,
    pub cleared: bool,
    history: VecDeque<String>,
    recall: Option<usize>,
    draft: String,
}

impl Shell {
    pub fn log(&mut self, line: String) {
        if self.lines.len() == MAX_LOG {
            self.lines.pop_front();
        }
        self.lines.push_back(line);
    }

    fn recall(&mut self, up: bool) {
        if self.history.is_empty() {
            return;
        }
        let end = self.history.len();
        if self.recall.is_none() {
            self.draft.clone_from(&self.input);
        }
        let index = self.recall.unwrap_or(end);
        let index = if up {
            index.saturating_sub(1)
        } else {
            (index + 1).min(end)
        };
        self.recall = (index < end).then_some(index);
        self.input
            .clone_from(self.history.get(index).unwrap_or(&self.draft));
        self.cursor = self.input.len();
    }

    pub fn key(&mut self, key: DecodedKey) {
        // Input is printable ASCII, so these offsets are also character boundaries.
        self.scroll = match key {
            RawKey(PageUp) => (self.scroll + 5).min(self.lines.len().saturating_sub(1)),
            RawKey(PageDown) => self.scroll.saturating_sub(5),
            _ => 0,
        };
        match key {
            RawKey(ArrowUp) => self.recall(true),
            RawKey(ArrowDown) => self.recall(false),
            RawKey(ArrowLeft) => self.cursor = self.cursor.saturating_sub(1),
            RawKey(ArrowRight) => self.cursor = (self.cursor + 1).min(self.input.len()),
            RawKey(Home) | Unicode('\x01') => self.cursor = 0,
            RawKey(End) | Unicode('\x05') => self.cursor = self.input.len(),
            Unicode('\x08') if self.cursor > 0 => {
                self.cursor -= 1;
                self.input.remove(self.cursor);
            }
            Unicode('\x7f') if self.cursor < self.input.len() => {
                self.input.remove(self.cursor);
            }
            Unicode('\x03' | '\x15') => {
                self.input.clear();
                self.cursor = 0;
                self.recall = None;
            }
            Unicode('\x0c') => self.clear(),
            Unicode('\n' | '\r') => {
                let input = core::mem::take(&mut self.input);
                self.cursor = 0;
                self.recall = None;
                let line = input.trim();
                if !line.is_empty() && self.history.back().map(String::as_str) != Some(line) {
                    if self.history.len() == MAX_HISTORY {
                        self.history.pop_front();
                    }
                    self.history.push_back(line.to_string());
                }
                self.log(format!("> {line}"));
                self.execute(line);
            }
            Unicode(c @ ' '..='~') if self.input.len() < MAX_LINE => {
                self.input.insert(self.cursor, c);
                self.cursor += 1;
            }
            _ => {}
        }
    }

    fn clear(&mut self) {
        self.lines.clear();
        self.cleared = true;
    }

    fn execute(&mut self, line: &str) {
        let (cmd, args) = line.split_once(' ').unwrap_or((line, ""));
        match cmd {
            "" => {}
            "help" => {
                self.log("help   clear    echo <text>   history   about".into());
                self.log("uptime   mem   reboot   shutdown".into());
                self.log("Up/Down: history   PgUp/PgDn: scroll   Ctrl+L: clear".into());
            }
            "clear" => self.clear(),
            "echo" => self.log(args.into()),
            "uptime" => self.log(format!("up {} s", interrupts::ticks() / 1000)),
            "mem" => self.log(format!(
                "Heap: {} / {} bytes",
                allocator::heap_used(),
                allocator::HEAP_SIZE
            )),
            "about" => {
                self.log(concat!("Claw OS ", env!("CARGO_PKG_VERSION"), "   Rust / x86_64").into())
            }
            "history" => {
                for i in 0..self.history.len() {
                    self.log(format!("{:2}  {}", i + 1, self.history[i]));
                }
            }
            "reboot" | "shutdown" if args.is_empty() => {
                power(cmd == "reboot");
                self.log("Power control unavailable".into());
            }
            _ => self.log(format!("Unknown command: {line}")),
        }
    }

    // One horizontally scrolling input row keeps the cursor visible even at MAX_LINE.
    pub fn visible_input(&self, columns: usize) -> (&str, usize) {
        let start = (self.cursor + 1).saturating_sub(columns);
        let end = self.input.len().min(start + columns);
        (&self.input[start..end], self.cursor - start)
    }
}

pub fn power(reboot: bool) {
    // i8042 reset or QEMU's ACPI PM1a control register (i440fx).
    unsafe {
        if reboot {
            Port::<u8>::new(0x64).write(0xfe);
        } else {
            Port::<u16>::new(0x604).write(0x2000);
        }
    }
}

pub fn run() -> ! {
    let mut shell = Shell::default();
    let mut input = Input::default();
    vga_buffer::enable_cursor();
    vga_buffer::display_shell(&shell);
    loop {
        match input.poll() {
            Some(Event::Key(key)) => shell.key(key),
            Some(Event::Overflow) => shell.log("Input queue full. Please retype.".into()),
            None => {
                x86_64::instructions::hlt();
                continue;
            }
            _ => continue,
        }
        vga_buffer::display_shell(&shell);
    }
}
