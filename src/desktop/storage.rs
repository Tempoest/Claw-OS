//! Small, opt-in note store for the packaged QEMU IDE image. Only the ten
//! sectors following our marker are writable. Each save uses the older slot,
//! flushes its data first and commits the checksum and generation last.
use alloc::string::String;
use claw_os::interrupts::ticks;
use x86_64::instructions::{hlt, interrupts, port::Port};

type Sector = [u8; 512];
const MARKER: u16 = 2048;
const SLOTS: [u16; 2] = [MARKER + 1, MARKER + 6];
pub(super) const LIMIT: usize = 2048;

fn wait(data: bool) -> Option<()> {
    // Called only on the main thread. A count of port reads is not a
    // timeout: a host cache flush can outlast thousands of guest I/O cycles.
    if !interrupts::are_enabled() {
        return None;
    }
    let start = ticks();
    while ticks().wrapping_sub(start) < 1500 {
        let status = unsafe { Port::<u8>::new(0x1f7).read() };
        if status == 0 || status == 0xff {
            return None;
        }
        if status & 0x80 == 0 {
            if status & 0x21 != 0 {
                return None;
            }
            if (status & 8 != 0) == data {
                return Some(());
            }
        }
        // The PIT wakes us at least once per tick, including with IRQ14 masked.
        hlt();
    }
    None
}

fn transfer(lba: u16, buf: &mut Sector, write: bool) -> Option<()> {
    if !(MARKER..=MARKER + 10).contains(&lba) || (write && lba == MARKER) {
        return None;
    }
    // Primary master, 28-bit LBA, one 512-byte sector. Polling only, IRQ14 masked.
    unsafe {
        Port::<u8>::new(0x1f6).write(0xe0);
        for _ in 0..4 {
            Port::<u8>::new(0x3f6).read();
        }
        wait(false)?;
        Port::<u8>::new(0x1f2).write(1);
        Port::<u8>::new(0x1f3).write(lba as u8);
        Port::<u8>::new(0x1f4).write((lba >> 8) as u8);
        Port::<u8>::new(0x1f5).write(0);
        Port::<u8>::new(0x1f7).write(if write { 0x30 } else { 0x20 });
        wait(true)?;
        let mut data = Port::<u16>::new(0x1f0);
        for word in buf.as_chunks_mut::<2>().0 {
            if write {
                data.write(u16::from_le_bytes(*word));
            } else {
                *word = data.read().to_le_bytes();
            }
        }
        wait(false)?;
        if write {
            Port::<u8>::new(0x1f7).write(0xe7);
            wait(false)?;
        }
    }
    Some(())
}

fn read(lba: u16) -> Option<Sector> {
    let mut buf = [0; 512];
    transfer(lba, &mut buf, false)?;
    Some(buf)
}

fn check_marker() -> Option<()> {
    let mut expected = [0; 512];
    let id = b"CLAW-NOTES-V1\0";
    expected[..id.len()].copy_from_slice(id);
    (read(MARKER)? == expected).then_some(())
}

fn checksum(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c9dc5, |sum, &v| {
        (sum ^ v as u32).wrapping_mul(0x01000193)
    })
}

fn read_slot(base: u16) -> Option<(u64, String)> {
    let header = read(base)?;
    if &header[..4] != b"NOTE" {
        return None;
    }
    let generation = u64::from_le_bytes(header[4..12].try_into().ok()?);
    let len = u16::from_le_bytes(header[12..14].try_into().ok()?) as usize;
    let sum = u32::from_le_bytes(header[14..18].try_into().ok()?);
    if checksum(&header[..18]).to_le_bytes() != header[18..22] || len > LIMIT || generation == 0 {
        return None;
    }
    let mut bytes = [0; LIMIT];
    for (i, chunk) in bytes.as_chunks_mut::<512>().0.iter_mut().enumerate() {
        chunk.copy_from_slice(&read(base + i as u16 + 1)?);
    }
    let text = &bytes[..len];
    if checksum(text) != sum {
        return None;
    }
    let text = core::str::from_utf8(text).ok()?;
    if !text
        .chars()
        .all(|ch| matches!(ch, ' '..='~' | '\n') || super::paint::UKRAINIAN.contains(ch))
    {
        return None;
    }
    Some((generation, text.into()))
}

pub(super) struct Store {
    generation: u64,
    next: usize,
}

impl Store {
    pub fn load() -> Option<(Self, String)> {
        check_marker()?;
        let mut state = Self {
            generation: 0,
            next: 0,
        };
        let mut text = String::new();
        for (i, &slot) in SLOTS.iter().enumerate() {
            if let Some((generation, stored)) = read_slot(slot)
                && generation > state.generation
            {
                state = Self {
                    generation,
                    next: 1 - i,
                };
                text = stored;
            }
        }
        Some((state, text))
    }

    pub fn save(&mut self, text: &str) -> bool {
        self.write(text).is_some()
    }

    fn write(&mut self, text: &str) -> Option<()> {
        check_marker()?;
        if text.len() > LIMIT {
            return None;
        }
        let base = SLOTS[self.next];
        let generation = self.generation.checked_add(1)?;
        let mut bytes = [0; LIMIT];
        bytes[..text.len()].copy_from_slice(text.as_bytes());
        for (i, chunk) in bytes.as_chunks_mut::<512>().0.iter_mut().enumerate() {
            transfer(base + 1 + i as u16, chunk, true)?;
        }
        let mut header = [0; 512];
        header[..4].copy_from_slice(b"NOTE");
        header[4..12].copy_from_slice(&generation.to_le_bytes());
        header[12..14].copy_from_slice(&(text.len() as u16).to_le_bytes());
        header[14..18].copy_from_slice(&checksum(text.as_bytes()).to_le_bytes());
        let sum = checksum(&header[..18]);
        header[18..22].copy_from_slice(&sum.to_le_bytes());
        transfer(base, &mut header, true)?;
        let (version, saved) = read_slot(base)?;
        if version != generation || saved != text {
            return None;
        }
        self.generation = generation;
        self.next = 1 - self.next;
        Some(())
    }
}
