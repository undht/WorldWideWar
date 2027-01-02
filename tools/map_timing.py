"""Measure native map mode clicks in a disposable Xvfb or hosted Windows session."""
import ctypes as c
import os
from pathlib import Path
import queue
import subprocess
import sys
import threading
import time


def windows_clicker(pid):
    from ctypes import wintypes as w
    user = c.WinDLL("user32", use_last_error=True)
    user.FindWindowW.restype = w.HWND
    handle = user.FindWindowW(None, "WorldWideWar | Kestrel Crossing")
    owner = w.DWORD()
    user.GetWindowThreadProcessId(w.HWND(handle), c.byref(owner))
    if owner.value != pid:
        raise RuntimeError("The test window is not the active Kestrel instance")

    def click(x):
        for message in (0x200, 0x201, 0x202):
            if not user.PostMessageW(w.HWND(handle), message, int(message == 0x201), x + (77 << 16)):
                raise c.WinError(c.get_last_error())
    return click


def linux_clicker(pid):
    # Use a dedicated test X server only. Never steer the shared desktop.
    if not os.environ.get("KESTREL_XVFB"):
        raise RuntimeError("Run under Xvfb with KESTREL_XVFB=1")
    x = c.CDLL("libX11.so.6")
    xt = c.CDLL("libXtst.so.6")
    x.XOpenDisplay.restype = c.c_void_p
    display = c.c_void_p(x.XOpenDisplay(None))
    if not display:
        raise RuntimeError("Xvfb connection failed")

    def click(px):
        xt.XTestFakeMotionEvent(display, 0, px, 77, 0)
        xt.XTestFakeButtonEvent(display, 1, 1, 0)
        xt.XTestFakeButtonEvent(display, 1, 0, 0)
        x.XFlush(display)
    return click


def measure(binary, regional):
    args = [binary, "--small", "--profile-map"]
    if regional:
        args.append("--region")
    lines = queue.Queue()
    with subprocess.Popen(args, stdout=subprocess.PIPE, text=True) as game:
        def reader():
            for line in game.stdout:
                lines.put(line.strip())
            lines.put("EXIT")

        threading.Thread(target=reader, daemon=True).start()

        def expect(text):
            line = lines.get(timeout=30)
            if not line.startswith(text):
                raise RuntimeError(f"Expected {text}, got {line}")
            return line

        try:
            expect("READY")
            click = windows_clicker(game.pid) if os.name == "nt" else linux_clicker(game.pid)
            samples = []
            for n in range(100):
                start = time.perf_counter_ns()
                click(45 if n % 2 else 183)  # Alternate Front and Terrain.
                expect(f"UPDATED {n+1}")
                samples.append((time.perf_counter_ns() - start) / 1e6)
            frames = expect("FRAMES")
            if game.wait(timeout=10) != 0:
                raise RuntimeError("Nonzero game exit")
            samples.sort()
            print(f"{'regional' if regional else 'local'} {frames} "
                  f"click_p50_ms={samples[49]:.3f} click_p99_ms={samples[98]:.3f}", flush=True)
        finally:
            if game.poll() is None:
                game.kill()


if __name__ == "__main__":
    for large in (False, True):
        measure(Path(sys.argv[1]).resolve(), large)
