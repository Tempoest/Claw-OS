#![no_std]
#![no_main]
#![feature(custom_test_frameworks)]
#![test_runner(claw_os::test_runner)]
#![reexport_test_harness_main = "test_main"]

extern crate alloc;
mod desktop;

use bootloader::{BootInfo, entry_point};
use claw_os::{
    allocator,
    memory::{self, BootInfoFrameAllocator},
    shell,
};
use core::panic::PanicInfo;
use x86_64::VirtAddr;

entry_point!(kernel_main);

fn kernel_main(boot_info: &'static BootInfo) -> ! {
    claw_os::init();
    let offset = VirtAddr::new(boot_info.physical_memory_offset);
    // SAFETY: this entry point is the unique owner of the boot mappings and free memory.
    let mut mapper = unsafe { memory::init(offset) };
    let mut frames = unsafe { BootInfoFrameAllocator::init(&boot_info.memory_map) };
    allocator::init_heap(&mut mapper, &mut frames).expect("heap initialization failed");

    #[cfg(test)]
    test_main();
    desktop::start(&mapper, offset);
    shell::run()
}

#[cfg(not(test))]
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    desktop::leave_graphics();
    claw_os::serial_println!("{}", info);
    claw_os::println!("{}", info);
    claw_os::hlt_loop();
}

#[cfg(test)]
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    claw_os::test_panic_handler(info)
}

#[test_case]
fn shell_edits_and_recall() {
    use pc_keyboard::{
        DecodedKey::{RawKey, Unicode},
        KeyCode::*,
    };
    let mut term = shell::Shell::default();
    for c in "echo ab".chars() {
        term.key(Unicode(c));
    }
    term.key(RawKey(ArrowLeft));
    term.key(Unicode('x'));
    term.key(Unicode('\n'));
    assert_eq!(term.lines.back().unwrap(), "axb");
    term.key(Unicode('z'));
    term.key(RawKey(ArrowUp));
    assert_eq!(term.input, "echo axb");
    term.key(RawKey(ArrowDown));
    assert_eq!(term.input, "z");
    for _ in 0..200 {
        term.key(Unicode('a'));
    }
    assert_eq!(term.visible_input(78).1, 77);
    term.key(RawKey(Home));
    assert_eq!(term.visible_input(78).1, 0);
}

#[test_case]
fn bounded_shell_session() {
    use pc_keyboard::DecodedKey::Unicode;
    let mut term = shell::Shell::default();
    for _ in 0..100 {
        for c in "help\nhistory\n".chars() {
            term.key(Unicode(c));
        }
    }
    assert!(term.lines.len() <= 64);
    term.key(Unicode('\x0c'));
    assert!(term.lines.is_empty());
}
