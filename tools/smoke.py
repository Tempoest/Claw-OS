"""Headless end-to-end checks for the BIOS image (Python 3 and QEMU)."""
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

IMAGE = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("claw_os.img")


class VM:
    def __init__(self, path, video="std", extra=(), disk=None):
        self.path = path
        self.serial = path / "serial.log"
        drive = f"file={disk},format=raw" if disk else f"file={IMAGE},format=raw,snapshot=on"
        self.proc = subprocess.Popen([
            "qemu-system-x86_64", "-m", "128M", "-vga", video, "-display", "none",
            "-drive", drive, "-nic", "none",
            "-qmp", "stdio", "-serial", f"file:{self.serial}", *extra
        ], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        assert "QMP" in self.read()
        self.command("qmp_capabilities")

    def read(self):
        line = self.proc.stdout.readline()
        if not line:
            raise RuntimeError(f"VM stopped: {self.proc.poll()}")
        return json.loads(line)

    def command(self, name, **args):
        data = {"execute": name, "arguments": args}
        self.proc.stdin.write(json.dumps(data) + "\n")
        self.proc.stdin.flush()
        while True:
            obj = self.read()
            if "return" in obj:
                return obj["return"]
            if "error" in obj:
                raise RuntimeError(obj)

    def keys(self, *keys):
        for key in keys:
            self.monitor(f"sendkey {key} 30")
            time.sleep(0.10)
        time.sleep(0.22)

    def monitor(self, line):
        msg = self.command("human-monitor-command", **{"command-line": line})
        assert msg == "", msg

    def ready(self, message="desktop ready mouse=true"):
        for _ in range(150):
            if self.serial.exists() and message in self.serial.read_text(errors="replace"):
                time.sleep(0.18)
                return
            time.sleep(0.1)
        raise RuntimeError(f"Boot timeout: {self.serial.read_text(errors='replace')}")

    def move(self, dx, dy):
        while dx or dy:
            mx, my = (max(-85, min(85, n)) for n in (dx, dy))
            self.monitor(f"mouse_move {mx} {my}")
            dx, dy = dx - mx, dy - my
            time.sleep(0.055)
        time.sleep(0.2)

    def button(self, down):
        self.monitor(f"mouse_button {int(down)}")
        time.sleep(0.2)

    def region(self, x, y, w, h):
        width, _, rgb = self.pixels()
        return b"".join(rgb[3*(row*width+x):3*(row*width+x+w)] for row in range(y, y+h))

    def screenshot(self, name):
        time.sleep(0.15)
        self.command("screendump", filename=str(self.path / (name + ".png")), format="png")

    def pixels(self):
        frame = self.path / "frame.ppm"
        self.command("screendump", filename=str(frame), format="ppm")
        with frame.open("rb") as dump:
            assert dump.readline().strip() == b"P6"
            w, h = map(int, dump.readline().split())
            assert dump.readline().strip() == b"255"
            return w, h, dump.read()

    def close(self):
        if self.proc.poll() is None:
            self.command("quit")
        self.proc.wait(timeout=5)


def desktop_test(tmp, disk):
    # Slow writes exercise the PIT-based timeout, including host cache flushes.
    vm = VM(tmp, disk=f"{disk},throttling.iops-write=10")
    try:
        vm.ready()
        assert vm.pixels()[:2] == (1280, 800)
        center = (450, 225, 370, 330)
        original = vm.region(*center)
        vm.keys("f1")
        assert original != vm.region(*center), "F1 did not open launcher"
        vm.keys("esc")
        assert original == vm.region(*center), "Esc did not restore desktop"
        vm.keys("alt-2")
        assert original != vm.region(*center), "Failed to switch workspaces"
        vm.keys("alt-1")
        assert original == vm.region(*center), "Terminal state was lost"
        print("PASS  desktop, launcher and workspaces")

        vm.keys("f1", "c", "a", "l", "ret")
        display = (765, 235, 260, 45)
        zero = vm.region(*display)
        vm.keys("3", "3", "slash", "2", "ret")
        result = vm.region(*display)
        assert zero != result, "Calculator did not update"
        vm.keys("c", "1", "6", "dot", "5")
        assert result == vm.region(*display), "33 / 2 did not yield 16.5"
        vm.keys("esc")
        print("PASS  app search and calculator")

        vm.move(-36, 157)
        vm.button(True)
        vm.button(False)
        # Compare the title, excluding the moving cursor in the title bar.
        header = (672, 183, 95, 30)
        notes = vm.region(*header)
        vm.move(170, -540)
        vm.button(True)
        vm.move(-460, 75)
        vm.button(False)
        moved = vm.region(212, 258, 95, 30)
        assert notes == moved, "Mouse failed to open and drag Notes"
        print("PASS  mouse launch and drag")

        vm.keys("alt-u", "shift-g", "h", "b", "d", "s", "n", "ctrl-s")
        time.sleep(1)
        first = vm.region(211, 305, 110, 30)
        vm.keys("shift-1", "ctrl-s")
        time.sleep(1)
        second = vm.region(211, 305, 110, 30)
        assert first != second, "The second edit did not render"
        vm.keys("f12", "s")
        assert vm.proc.wait(timeout=5) == 0
    finally:
        vm.close()

    data = disk.read_bytes()
    assert data[:2049*512] == IMAGE.read_bytes()[:2049*512], "Boot data changed"
    assert data[2059*512:] == IMAGE.read_bytes()[2059*512:], "Write past end of volume"
    assert data[2050*512:].startswith("Привіт".encode())
    assert data[2055*512:].startswith("Привіт!".encode())
    for expected in [second, first]:
        vm = VM(tmp, disk=disk)
        try:
            vm.ready()
            vm.keys("f3")
            assert expected == vm.region(671, 230, 110, 30), "Incorrect note after cold boot"
        finally:
            vm.close()
        if expected == second:
            # Simulate an interrupted write in the scratch copy only.
            with disk.open("r+b") as f:
                f.seek(2055 * 512)
                f.write(b"\0")
    print("PASS  Ukrainian input, save, shutdown, cold boot and recovery")


def console_test(tmp):
    vm = VM(tmp, "cirrus")
    try:
        vm.ready("VGA console")
        assert vm.pixels()[:2] == (720, 400)
        vm.keys("e", "c", "h", "o", "spc", "t", "e", "s", "t", "ret")
        line = vm.region(0, 368, 36, 16)
        assert any(line), "Missing echo output"
        vm.keys("up", "ret")
        assert vm.region(0, 368, 36, 16) == line, "History changed the command"
        vm.keys("s", "h", "u", "t", "d", "o", "w", "n", "ret")
        assert vm.proc.wait(timeout=5) == 0
        print("PASS  text fallback, echo, history and shutdown")
    finally:
        vm.close()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temp:
        tmp = Path(temp)
        disk = tmp / "scratch.img"
        shutil.copyfile(IMAGE, disk)
        with disk.open("r+b") as f:
            f.seek(2048 * 512)
            if f.read(14) != b"CLAW-NOTES-V1\0":
                raise ValueError("Run tools/package.py first")
            f.seek(2049 * 512)
            f.write(bytes(10 * 512))
        desktop_test(tmp, disk)
        console_test(tmp)
