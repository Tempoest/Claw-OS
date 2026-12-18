//! Interrupts only collect bytes. The event loop decodes them and owns all UI state.
use pc_keyboard::{DecodedKey, HandleControl, KeyCode, KeyState, Keyboard, ScancodeSet1, layouts};
use spin::Mutex;
use x86_64::instructions::{interrupts, port::Port};

const CAPACITY: usize = 1024;
static QUEUE: Mutex<Queue> = Mutex::new(Queue::new());

struct Queue {
    bytes: [(bool, u8); CAPACITY],
    start: usize,
    len: usize,
    overflow: bool,
}

impl Queue {
    const fn new() -> Self {
        Self {
            bytes: [(false, 0); CAPACITY],
            start: 0,
            len: 0,
            overflow: false,
        }
    }

    fn push(&mut self, mouse: bool, data: u8) {
        if self.len == CAPACITY {
            self.overflow = true;
            return;
        }
        self.bytes[(self.start + self.len) % CAPACITY] = (mouse, data);
        self.len += 1;
    }

    fn pop(&mut self) -> Option<(bool, u8)> {
        if self.len == 0 {
            return None;
        }
        let byte = self.bytes[self.start];
        self.start = (self.start + 1) % CAPACITY;
        self.len -= 1;
        Some(byte)
    }
}

pub(crate) fn receive() {
    // IRQ1 and IRQ12 share the data port. Check the source before reading it.
    unsafe {
        let status = Port::<u8>::new(0x64).read();
        if status & 1 != 0 {
            QUEUE
                .lock()
                .push(status & 0x20 != 0, Port::<u8>::new(0x60).read());
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Key(DecodedKey),
    Alt(DecodedKey),
    Pointer { dx: i32, dy: i32, down: bool },
    Overflow,
}

pub struct Input {
    keyboard: Keyboard<layouts::Us104Key, ScancodeSet1>,
    alt: bool,
    packet: [u8; 3],
    count: usize,
}

impl Default for Input {
    fn default() -> Self {
        Self {
            keyboard: Keyboard::new(
                ScancodeSet1::new(),
                layouts::Us104Key,
                HandleControl::MapLettersToUnicode,
            ),
            alt: false,
            packet: [0; 3],
            count: 0,
        }
    }
}

impl Input {
    pub fn poll(&mut self) -> Option<Event> {
        loop {
            let item = interrupts::without_interrupts(|| {
                let mut queue = QUEUE.lock();
                if queue.overflow {
                    queue.overflow = false;
                    queue.len = 0;
                    Err(())
                } else {
                    Ok(queue.pop())
                }
            });
            let Ok(byte) = item else {
                // A missing release code or packet byte must not leave modifiers stuck.
                *self = Self::default();
                return Some(Event::Overflow);
            };
            let (mouse, byte) = byte?;
            if let Some(event) = self.decode(mouse, byte) {
                return Some(event);
            }
        }
    }

    fn decode(&mut self, mouse: bool, byte: u8) -> Option<Event> {
        if !mouse {
            let key = self.keyboard.add_byte(byte).ok()??;
            if key.code == KeyCode::LAlt {
                self.alt = key.state == KeyState::Down;
                return None;
            }
            let key = self.keyboard.process_keyevent(key)?;
            return Some(if self.alt {
                Event::Alt(key)
            } else {
                Event::Key(key)
            });
        }
        if self.count == 0 && byte & 8 == 0 {
            return None;
        }
        self.packet[self.count] = byte;
        self.count += 1;
        if self.count < 3 {
            return None;
        }
        self.count = 0;
        let [flags, x, y] = self.packet;
        if flags & 0xc0 != 0 {
            return None;
        }
        Some(Event::Pointer {
            dx: x as i32 - ((flags as i32 & 0x10) << 4),
            dy: ((flags as i32 & 0x20) << 3) - y as i32,
            down: flags & 1 != 0,
        })
    }
}

// Use bounded polling during setup only. Missing mouse hardware should leave a
// fully keyboard-operated desktop. The PIC keeps IRQ12 masked until the ACK.
pub fn enable_mouse() -> bool {
    fn wait(mask: u8, value: u8) -> bool {
        (0..10_000).any(|_| unsafe { Port::<u8>::new(0x64).read() & mask == value })
    }
    fn send(port: u16, byte: u8) -> bool {
        if !wait(2, 0) {
            return false;
        }
        unsafe {
            Port::<u8>::new(port).write(byte);
        }
        true
    }
    interrupts::without_interrupts(|| unsafe {
        let mut data = Port::<u8>::new(0x60);
        if !send(0x64, 0xa8) || !send(0x64, 0x20) || !wait(1, 1) {
            return false;
        }
        let config = (data.read() | 3) & !0x20;
        if !send(0x64, 0x60)
            || !send(0x60, config)
            || !send(0x64, 0xd4)
            || !send(0x60, 0xf4)
            || !wait(1, 1)
            || data.read() != 0xfa
        {
            return false;
        }
        crate::interrupts::PICS.lock().write_masks(0xf8, 0xef);
        true
    })
}

#[test_case]
fn burst_of_input() {
    let mut queue = Queue::new();
    let mut input = Input::default();
    for _ in 0..8 {
        for code in [0x1e, 0x9e, 0x1c, 0x9c] {
            queue.push(false, code);
        }
    }
    for _ in 0..8 {
        for expected in [Some('a'), None, Some('\n'), None] {
            let (mouse, byte) = queue.pop().expect("lost key");
            assert_eq!(
                input.decode(mouse, byte),
                expected.map(|c| Event::Key(DecodedKey::Unicode(c)))
            );
        }
    }
    assert!(queue.pop().is_none());
}

#[test_case]
fn pointer_sign_and_resync() {
    let mut input = Input::default();
    for byte in [0, 0x19, 255] {
        assert_eq!(input.decode(true, byte), None);
    }
    assert_eq!(
        input.decode(true, 5),
        Some(Event::Pointer {
            dx: -1,
            dy: -5,
            down: true
        })
    );
}
