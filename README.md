# Claw OS 🦀

[![ci](https://github.com/Tempoest/Claw-OS/actions/workflows/ci.yml/badge.svg)](https://github.com/Tempoest/Claw-OS/actions/workflows/ci.yml)

An experimental x86_64 operating system written in Rust for Terra by Hack Club. It started with [Writing an OS in Rust](https://os.phil-opp.com/). Its desktop draws directly to the QEMU framebuffer and takes visual inspiration from Hyprland.

![Claw OS running in QEMU with its terminal, dock and quick settings](docs/screenshot.png)

## Start in QEMU

Install [QEMU](https://www.qemu.org/download/) with the x86 system emulator. Download the [BIOS disk image](docs/claw_os.img?raw=true) into a writable folder. Open a terminal in that folder and run the same command on Windows, macOS or Linux.

```sh
qemu-system-x86_64 -m 128M -vga std -nic none -rtc base=localtime -drive format=raw,if=ide,file=claw_os.img
```

With a clone of the repository, use `docs/claw_os.img` as the input file or copy it to a new name before use. Keep a personal copy for notes. **Saving a note changes the disk image.** Never commit or distribute an image you used for private notes.

Click inside QEMU to capture input. Use the QEMU release shortcut (normally Ctrl+Alt+G) to return to the host. The clock reads the emulated RTC. The default PC machine, standard VGA and PS/2 devices are the supported setup. Try `-vga cirrus` for the text console.

## Controls

| Key | Action |
| --- | --- |
| F1 or Alt+Space | Find an app. Type to filter, use arrows or Tab, then Enter |
| F2, F3, F4 | Open Terminal, Notes or Calculator |
| F5, F6 | Show shortcuts or toggle quick settings |
| Alt+C, Alt+P | Cycle accent or toggle planets while quick settings is open |
| Alt+1 through Alt+3 | Switch workspaces |
| Tab or Alt+Tab | Cycle visible windows |
| Alt+Left, Alt+Right | Snap the active window to a side |
| Esc | Dismiss a menu, then close the focused window |
| Alt+Q | Close the focused window |
| Alt+U in Notes | Switch US / Ukrainian input. Click the US or UA indicator for the same action |
| Ctrl+S in Notes | Save the shared note to the image |
| F12 | Open power controls. R restarts, S shuts down, Esc cancels |

Drag title bars with the left mouse button. The dock opens apps. Each workspace keeps its own terminal and calculator. Closing a window preserves its state until restart.

The shell accepts `help`, `clear`, `uptime`, `mem`, `about`, `history`, `echo <text>`, `reboot`, and `shutdown`. Use Up/Down for history, Left/Right and Home/End to edit, Page Up/Down to scroll and Ctrl+L to clear. Shell commands use the US layout and accept up to 128 ASCII characters.

Notes shares one UTF-8 document across workspaces. It holds up to 2,048 **bytes**. Ctrl+S alternates between two checksummed copies in the packaged primary IDE image. A damaged latest copy falls back to the older valid save. Both copies are plaintext. Without the Claw Notes marker the editor displays **RAM only**. Changes then last until restart.

Calculator evaluates operations from left to right with six decimal places of precision. The `%` key returns a remainder.

## Build and test

Install rustup, Python 3 and QEMU. The Rust toolchain is pinned by `rust-toolchain.toml`. From the repository root run the following commands. Windows users can substitute `py -3` for `python3`.

```sh
cargo install bootimage
cargo test --locked
cargo bootimage --release
python3 tools/package.py target/x86_64-claw_os/release/bootimage-claw_os.bin claw_os.img
python3 tools/smoke.py claw_os.img
```

Use a fresh filename for each packaged disk. The packager reserves the note area and refuses to overwrite an existing file. The smoke tests operate on a disposable copy. They exercise keyboard and mouse input, graphics, the text fallback, shutdown, cold boot and recovery from an interrupted save.

The kernel uses its own page tables, heap, interrupt handlers, PS/2 input queue and software renderer. The display driver targets [QEMU standard VGA](https://www.qemu.org/docs/master/specs/standard-vga.html). The bundled bitmap fonts derive from Ubuntu and Ubuntu Mono under the [Ubuntu Font Licence](assets/UFL.txt). Only regenerating these tables with `tools/fonts.py` requires Pillow and the original font files.

## Scope

Claw OS targets a BIOS virtual machine. All built-in tools run inside the kernel. It has no user processes, networking, general-purpose filesystem, Linux application support or hardware installation workflow. Use QEMU with a disposable virtual disk for experiments.
