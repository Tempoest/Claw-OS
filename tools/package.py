"""Package a BIOS image with an explicitly reserved Claw Notes volume.

Pass a fresh output filename. Refuse to overwrite an existing image, which
may contain saved notes. Only the packaged image has persistence.
"""
from pathlib import Path
import sys

boot = Path(sys.argv[1]).read_bytes()
offset = 2048 * 512
if len(boot) > offset or boot[510:512] != b"\x55\xaa":
    raise ValueError("Invalid or oversized Claw OS BIOS image")

with Path(sys.argv[2]).open("xb") as disk:
    disk.write(boot)
    disk.seek(offset)
    disk.write(b"CLAW-NOTES-V1\0")
    disk.truncate(2 * 1024 * 1024)
