#!/usr/bin/env python3
"""Exercise Quick Open resize on a nested local workspace over GTK Broadway."""
import argparse
import json
import os
from pathlib import Path
import socket
import subprocess
import tempfile
import time
import tty


def fixture():
    tty.setraw(0)
    pane = 1 + len(list(Path().glob("*.ready")))
    Path(f"{pane}.ready").touch()
    os.write(1, f"Pane {pane}\r\n".encode())
    # Any palette keystroke leaking into any PTY invalidates the run.
    for index in range(8):
        for byte in b"\x1b[A\x1b[B\x1b[C\x1b[Dx":
            data = os.read(0, 1)
            if not data:
                return
            if data != bytes([byte]) or pane not in (4, 5):
                Path("unexpected").touch()
                return
        grid = os.get_terminal_size(0)
        Path(f"{pane}.{index}").write_text(json.dumps(grid))
        os.write(1, f"{grid.columns} x {grid.lines}\r\n".encode())


def probe(page, args, home, launch):
    def committed_layout():
        deadline = time.monotonic() + 5
        while time.monotonic() < deadline:
            try:
                storage = json.loads((home / "default/storage.json").read_text())
                layout = json.loads(storage["localLayoutV1"])
                if layout["ids"] == [1, 2, 3, 4] and layout["selected"] == 4:
                    return layout
            except (FileNotFoundError, KeyError, json.JSONDecodeError):
                pass
            page.wait_for_timeout(80)
        raise RuntimeError("No committed four-pane layout with pane 4 selected")

    key = page.keyboard.press

    def wait(name):
        deadline = time.monotonic() + 8
        while not (home / name).exists():
            assert not (home / "unexpected").exists(), "Unexpected PTY input"
            if time.monotonic() > deadline:
                raise RuntimeError(f"Missing checkpoint {name}")
            page.wait_for_timeout(50)
        page.wait_for_timeout(400)

    def capture(name):
        page.screenshot(path=str(args.output.with_suffix(f".{name}.png")),
                        clip=dict(x=0, y=0, width=1090, height=710))

    def checkpoint(pane, index):
        for arrow in ("Up", "Down", "Right", "Left"):
            key("Arrow" + arrow)
        key("x")
        wait(f"{pane}.{index}")
        return json.loads((home / f"{pane}.{index}").read_text())

    launch()
    page.wait_for_timeout(2400)
    for pane, shortcut in enumerate("ldde", 1):
        key("Control+Shift+" + shortcut)
        wait(f"{pane}.ready")
    grids = [checkpoint(4, 0)]
    layout = committed_layout()
    for i, command in enumerate(("widen", "narrow", "taller", "shorter", "widen", "taller"), 1):
        key("Control+Shift+p")
        page.wait_for_timeout(450)
        if i == 1:
            page.keyboard.type("resize", delay=60)
            page.wait_for_timeout(350)
            capture("commands")
            key("Control+a")
        page.keyboard.type(command, delay=60)
        page.wait_for_timeout(350)
        key("Enter")
        page.wait_for_timeout(650)
        grids.append(checkpoint(4, i))
        deadline = time.monotonic() + 6
        while (saved := committed_layout()) == layout:
            assert time.monotonic() < deadline, f"Resize not saved: {command}"
            page.wait_for_timeout(80)
        layout = saved
        root = layout["groups"][0]["Cut"]
        middle = root["children"][1]["Cut"]
        inner = middle["children"][1]["Cut"]
        assert root["ratio"] == 0.5
        assert middle["ratio"] == (0.45 if i in (1, 5, 6) else 0.5), middle
        assert inner["ratio"] == (0.45 if i in (3, 6) else 0.5), inner
    capture("resized")
    cols, rows = grids[0]
    assert grids[1][0] > cols and grids[1][1] == rows
    assert grids[3][0] == cols and grids[3][1] > rows
    assert grids[0] == grids[2] == grids[4]
    assert grids[6] == [grids[1][0], grids[3][1]]
    launch()
    page.wait_for_timeout(2400)
    assert not (home / "5.ready").exists()
    capture("restored")
    key("Control+Shift+l")
    wait("5.ready")
    restored = checkpoint(5, 0)
    assert committed_layout() == layout
    assert not (home / "unexpected").exists()
    # Window frame insets can differ after restart.
    assert all(abs(a - b) <= 1 for a, b in zip(restored, grids[-1])), restored
    result = dict(grids=grids, restored=restored, layout=layout)
    args.output.write_text(json.dumps(result, indent=2) + "\n")
    print("Nested resize, shell arrows, focus and restart OK:", grids, restored)


def main():
    from playwright.sync_api import sync_playwright
    parser = argparse.ArgumentParser()
    parser.add_argument("output", type=Path)
    parser.add_argument("--binary", type=Path, default=Path("target/debug/zeterm"))
    parser.add_argument("--dark", action="store_true")
    args = parser.parse_args()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp, sync_playwright() as pw:
        home = Path(tmp)
        (home / "default").mkdir()
        prefs = dict(welcomeSeenV1="1", appearance="dark" if args.dark else "light")
        (home / "default/storage.json").write_text(json.dumps(prefs))
        shell = home / "probe"
        shell.write_bytes(Path(__file__).read_bytes())
        shell.chmod(0o700)
        browser = pw.chromium.launch()
        page = browser.new_page(viewport=dict(width=1520, height=1040))
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            port = str(sock.getsockname()[1])
        env = dict(PATH="/usr/bin:/bin", HOME=tmp, XDG_DATA_HOME=tmp, LANG="C.UTF-8",
                   GDK_BACKEND="broadway", BROADWAY_DISPLAY=":" + port, GSK_RENDERER="broadway",
                   XDG_CACHE_HOME=str(Path.home() / ".cache"), SHELL=str(shell), RESIZE_PROBE="1")
        app = None

        def launch():
            nonlocal app
            if app:
                app.kill()
                app.wait(timeout=5)
                page.wait_for_timeout(500)
            app = subprocess.Popen([args.binary.resolve()], cwd=home, env=env)

        server = subprocess.Popen(["gtk4-broadwayd", "-a", "127.0.0.1", "-p", port, ":" + port],
                                  stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        try:
            assert b"Listening" in server.stdout.readline()
            page.goto(f"http://127.0.0.1:{port}/")
            probe(page, args, home, launch)
        except Exception:
            page.screenshot(path=str(args.output.with_suffix(".failure.png")))
            raise
        finally:
            for proc in (app, server):
                if proc:
                    proc.kill()
                    proc.wait(timeout=5)
            browser.close()


if __name__ == "__main__":
    if os.getenv("RESIZE_PROBE") == "1":
        fixture()
    else:
        main()
