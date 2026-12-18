#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Color {
    Black = 0,
    Blue = 1,
    Green = 2,
    Cyan = 3,
    Red = 4,
    Magenta = 5,
    Brown = 6,
    LightGray = 7,
    DarkGray = 8,
    LightBlue = 9,
    LightGreen = 10,
    LightCyan = 11,
    LightRed = 12,
    Pink = 13,
    Yellow = 14,
    White = 15,
}

use x86_64::instructions::port::Port;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct ColorCode(u8);

impl ColorCode {
    fn new(foreground: Color, background: Color) -> ColorCode {
        ColorCode((background as u8) << 4 | (foreground as u8))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
struct ScreenChar {
    ascii_character: u8,
    color_code: ColorCode,
}

const BUFFER_HEIGHT: usize = 25;
const BUFFER_WIDTH: usize = 80;

use volatile::Volatile;
struct Buffer {
    chars: [[Volatile<ScreenChar>; BUFFER_WIDTH]; BUFFER_HEIGHT],
}

pub struct Writer {
    column_position: usize,
    wrapped_rows: usize,
    color_code: ColorCode,
    buffer: &'static mut Buffer,
}

impl Writer {
    pub fn write_byte(&mut self, byte: u8) {
        match byte {
            b'\n' => {
                self.wrapped_rows = 0;
                self.new_line();
                self.update_cursor();
            }
            byte => {
                if self.column_position >= BUFFER_WIDTH {
                    self.new_line();
                    self.wrapped_rows = (self.wrapped_rows + 1).min(BUFFER_HEIGHT - 1);
                }

                let row = BUFFER_HEIGHT - 1;
                let col = self.column_position;

                let color_code = self.color_code;
                self.buffer.chars[row][col].write(ScreenChar {
                    ascii_character: byte,
                    color_code,
                });
                self.column_position += 1;
                self.update_cursor();
            }
        }
    }

    pub fn backspace(&mut self) {
        // Only undo automatic wrapping, never cross an explicit newline.
        if self.column_position == 0 && self.wrapped_rows > 0 {
            for row in (1..BUFFER_HEIGHT).rev() {
                for col in 0..BUFFER_WIDTH {
                    let ch = self.buffer.chars[row - 1][col].read();
                    self.buffer.chars[row][col].write(ch);
                }
            }
            self.clear_row(0);
            self.wrapped_rows -= 1;
            self.column_position = BUFFER_WIDTH;
        }
        if self.column_position > 0 {
            self.column_position -= 1;
            self.buffer.chars[BUFFER_HEIGHT - 1][self.column_position].write(ScreenChar {
                ascii_character: b' ',
                color_code: self.color_code,
            })
        }
        self.update_cursor();
    }

    pub fn clear(&mut self) {
        self.wrapped_rows = 0;
        for row in 0..BUFFER_HEIGHT {
            self.clear_row(row)
        }
        self.column_position = 0;
        self.update_cursor();
    }

    fn update_cursor(&self) {
        self.cursor_at(self.column_position);
    }

    fn cursor_at(&self, column: usize) {
        let pos = ((BUFFER_HEIGHT - 1) * BUFFER_WIDTH + column.min(BUFFER_WIDTH - 1)) as u16;
        let mut index: Port<u8> = Port::new(0x3D4);
        let mut data: Port<u8> = Port::new(0x3D5);
        unsafe {
            index.write(0x0F);
            data.write((pos & 0xFF) as u8);
            index.write(0x0E);
            data.write(((pos >> 8) & 0xFF) as u8);
        }
    }
}

impl Writer {
    pub fn write_string(&mut self, s: &str) {
        for byte in s.bytes() {
            match byte {
                0x20..=0x7e | b'\n' => self.write_byte(byte),
                _ => self.write_byte(0xfe),
            }
        }
    }
}

impl Writer {
    fn new_line(&mut self) {
        for row in 1..BUFFER_HEIGHT {
            for col in 0..BUFFER_WIDTH {
                let character = self.buffer.chars[row][col].read();
                self.buffer.chars[row - 1][col].write(character);
            }
        }
        self.clear_row(BUFFER_HEIGHT - 1);
        self.column_position = 0;
    }
}

impl Writer {
    fn clear_row(&mut self, row: usize) {
        let blank = ScreenChar {
            ascii_character: b' ',
            color_code: self.color_code,
        };
        for col in 0..BUFFER_WIDTH {
            self.buffer.chars[row][col].write(blank);
        }
    }
}

use lazy_static::lazy_static;
use spin::Mutex;

pub fn print_colored(foreground: Color, background: Color, args: core::fmt::Arguments) {
    use core::fmt::Write;
    use x86_64::instructions::interrupts;
    interrupts::without_interrupts(|| {
        let mut writer = WRITER.lock();
        let old = writer.color_code;
        writer.color_code = ColorCode::new(foreground, background);
        let _ = writer.write_fmt(args);
        writer.color_code = old;
    });
}

lazy_static! {
    pub static ref WRITER: Mutex<Writer> = Mutex::new(Writer {
        column_position: 0,
        wrapped_rows: 0,
        color_code: ColorCode::new(Color::Yellow, Color::Black),
        buffer: unsafe { &mut *(0xb8000 as *mut Buffer) },
    });
}

use core::fmt;

impl fmt::Write for Writer {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.write_string(s);
        Ok(())
    }
}

#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => ($crate::vga_buffer::_print(format_args!($($arg)*)));
}

#[macro_export]
macro_rules! println {
    () => ($crate::print!("\n"));
    ($($arg:tt)*) => ($crate::print!("{}\n", format_args!($($arg)*)));
}

#[macro_export]
macro_rules! print_color {
    ($fg:expr, $bg:expr, $($arg:tt)*) => (
        $crate::vga_buffer::print_colored($fg, $bg, format_args!($($arg)*))
    );
}

#[macro_export]
macro_rules! println_color {
    ($fg:expr, $bg:expr) => (
        $crate::print_color!($fg, $bg, "\n")
    );
    ($fg:expr, $bg:expr, $($arg:tt)*) => (
        $crate::print_color!($fg, $bg, "{}\n", format_args!($($arg)*))
    );
}

#[doc(hidden)]
pub fn _print(args: fmt::Arguments) {
    use core::fmt::Write;
    use x86_64::instructions::interrupts;

    interrupts::without_interrupts(|| {
        let _ = WRITER.lock().write_fmt(args);
    });
}

pub fn enable_cursor() {
    let mut index: Port<u8> = Port::new(0x3D4);
    let mut data: Port<u8> = Port::new(0x3D5);
    unsafe {
        index.write(0x0A);
        data.write(0x00);
        index.write(0x0B);
        data.write(0x0F);
    }
}

pub fn display_shell(shell: &crate::shell::Shell) {
    use Color::*;
    x86_64::instructions::interrupts::without_interrupts(|| {
        let mut writer = WRITER.lock();
        let (input, cursor) = shell.visible_input(BUFFER_WIDTH - 2);
        let mut rows = [[b' '; BUFFER_WIDTH]; BUFFER_HEIGHT];
        let header = b"Claw OS   /   VGA console     Type help for commands";
        rows[0][..header.len()].copy_from_slice(header);
        let mut row = BUFFER_HEIGHT - 1;
        for line in shell.lines.iter().rev().skip(shell.scroll) {
            let bytes = if line.is_empty() {
                b" " as &[u8]
            } else {
                line.as_bytes()
            };
            for chunk in bytes.chunks(BUFFER_WIDTH).rev() {
                if row == 1 {
                    break;
                }
                row -= 1;
                rows[row][..chunk.len()].copy_from_slice(chunk);
            }
        }
        rows[BUFFER_HEIGHT - 1][0] = b'>';
        rows[BUFFER_HEIGHT - 1][2..2 + input.len()].copy_from_slice(input.as_bytes());
        for (y, line) in rows.iter().enumerate() {
            let color = if y == 0 {
                LightCyan
            } else if line[0] == b'>' {
                LightGreen
            } else {
                LightGray
            };
            for (slot, &byte) in writer.buffer.chars[y].iter_mut().zip(line) {
                slot.write(ScreenChar {
                    ascii_character: byte,
                    color_code: ColorCode::new(color, Black),
                });
            }
        }
        writer.column_position = 2 + input.len();
        writer.cursor_at(cursor + 2);
    });
}

pub fn backspace() {
    use x86_64::instructions::interrupts;
    interrupts::without_interrupts(|| WRITER.lock().backspace());
}

pub fn clear() {
    use x86_64::instructions::interrupts;
    interrupts::without_interrupts(|| WRITER.lock().clear());
}

#[test_case]
fn erase_across_soft_wrap() {
    x86_64::instructions::interrupts::without_interrupts(|| {
        let mut writer = WRITER.lock();
        writer.clear();
        for _ in 0..=BUFFER_WIDTH {
            writer.write_byte(b'a');
        }
        writer.backspace();
        writer.backspace();
        assert_eq!(writer.column_position, BUFFER_WIDTH - 1);
        assert_eq!(
            writer.buffer.chars[BUFFER_HEIGHT - 1][BUFFER_WIDTH - 1]
                .read()
                .ascii_character,
            b' '
        );
        writer.clear();
    });
}

#[test_case]
fn test_println_simple() {
    println!("test_println_simple output");
}

#[test_case]
fn test_println_many() {
    for _ in 0..200 {
        println!("test_println_many output");
    }
}

#[test_case]
fn test_println_output() {
    use core::fmt::Write;
    use x86_64::instructions::interrupts;

    let s = "Some test string that fits on a single line";
    interrupts::without_interrupts(|| {
        let mut writer = WRITER.lock();
        writeln!(writer, "\n{}", s).expect("writeln failed");
        for (i, c) in s.chars().enumerate() {
            let screen_char = writer.buffer.chars[BUFFER_HEIGHT - 2][i].read();
            assert_eq!(char::from(screen_char.ascii_character), c);
        }
    });
}
