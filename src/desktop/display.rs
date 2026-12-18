//! QEMU std VGA, PCI bus 0. See https://www.qemu.org/docs/master/specs/standard-vga.html
use super::paint::{HEIGHT, PIXELS, WIDTH};
use core::sync::atomic::{AtomicBool, Ordering};
use x86_64::{VirtAddr, instructions::port::Port, structures::paging::Translate};

static ACTIVE: AtomicBool = AtomicBool::new(false);

fn pci_read(slot: u32, reg: u32) -> u32 {
    unsafe {
        Port::<u32>::new(0xcf8).write(0x8000_0000 | (slot << 11) | reg);
        Port::<u32>::new(0xcfc).read()
    }
}

fn read(index: u16) -> u16 {
    unsafe {
        Port::<u16>::new(0x1ce).write(index);
        Port::<u16>::new(0x1cf).read()
    }
}

fn write(index: u16, value: u16) {
    unsafe {
        Port::<u16>::new(0x1ce).write(index);
        Port::<u16>::new(0x1cf).write(value);
    }
}

pub(super) struct Display(*mut u32);

impl Display {
    pub fn open(mapper: &impl Translate, offset: VirtAddr) -> Option<Self> {
        let slot = (0..32).find(|&slot| pci_read(slot, 0) == 0x1111_1234)?;
        let bar = pci_read(slot, 0x10);
        let base = (bar & !0xf) as u64;
        if bar & 7 != 0
            || base == 0
            || pci_read(slot, 4) & 2 == 0
            || !(0xb0c0..=0xb0c5).contains(&read(0))
            || (read(10) as usize) * 65536 < PIXELS * 4
        {
            return None;
        }
        // The bootloader maps up to the last E820 region. Some machines
        // put the PCI hole above it. Never assume a fixed BAR or mapping.
        for n in (0..PIXELS * 4).step_by(4096) {
            let addr = base + n as u64;
            if mapper.translate_addr(offset + addr)?.as_u64() != addr {
                return None;
            }
        }
        write(4, 0);
        write(1, WIDTH as u16);
        write(2, HEIGHT as u16);
        write(3, 32);
        write(4, 0x41); // linear framebuffer
        if read(1) != WIDTH as u16 || read(2) != HEIGHT as u16 || read(3) != 32 || read(4) & 1 == 0
        {
            write(4, 0);
            return None;
        }
        ACTIVE.store(true, Ordering::Relaxed);
        Some(Self((offset + base).as_mut_ptr()))
    }

    pub fn present(&mut self, pixels: &[u32; PIXELS]) {
        // Explicit device writes, with no SSE dependency. The source is in
        // normal RAM and the entire destination was checked before mode set.
        unsafe {
            core::arch::asm!("cld", "rep movsd",
                inout("rsi") pixels.as_ptr() => _,
                inout("rdi") self.0 => _,
                inout("rcx") PIXELS => _,
                options(nostack));
        }
    }

    pub fn cursor(&mut self, x: i32, y: i32, erase: Option<&[u32; PIXELS]>) {
        const ARROW: [&[u8]; 20] = [
            b"#",
            b"##",
            b"#.#",
            b"#..#",
            b"#...#",
            b"#....#",
            b"#.....#",
            b"#......#",
            b"#.......#",
            b"#........#",
            b"#.........#",
            b"#..........#",
            b"#......######",
            b"#...#..#",
            b"#..# #..#",
            b"#.#  #..#",
            b"##    #..#",
            b"      #..#",
            b"       ##",
            b"",
        ];
        for (j, row) in ARROW.iter().enumerate() {
            for (i, &ch) in row.iter().enumerate() {
                let (px, py) = (x + i as i32, y + j as i32);
                if ch == b' ' || !(0..WIDTH).contains(&px) || !(0..HEIGHT).contains(&py) {
                    continue;
                }
                let pos = (py * WIDTH + px) as usize;
                let color =
                    erase.map_or(if ch == b'#' { 0x151225 } else { 0xffffff }, |src| src[pos]);
                unsafe {
                    self.0.add(pos).write_volatile(color);
                }
            }
        }
    }
}

#[cfg(not(test))]
pub(crate) fn leave_graphics() {
    if ACTIVE.swap(false, Ordering::Relaxed) {
        write(4, 0);
    }
}
