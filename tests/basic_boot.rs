#![no_std]
#![no_main]
#![feature(custom_test_frameworks)]
#![reexport_test_harness_main = "test_main"]
#![test_runner(claw_os::test_runner)]

use core::panic::PanicInfo;

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    claw_os::init();
    test_main();
    claw_os::hlt_loop()
}

#[test_case]
fn timer_interrupts_reach_kernel() {
    let start = claw_os::interrupts::ticks();
    x86_64::instructions::hlt();
    assert!(claw_os::interrupts::ticks() > start);
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    claw_os::test_panic_handler(info)
}
