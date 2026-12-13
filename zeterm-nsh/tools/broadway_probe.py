#!/usr/bin/env python3
"""Linux GTK Broadway probe. Records transport-visible frames, not physical presentation."""
import argparse
import json
import math
import os
import signal
import socket
from pathlib import Path
import subprocess
import tempfile
import time
import tty


def diagnostic_log():
    # GTK writes FPS counters synchronously. Keep these off the measured filesystem.
    return os.fdopen(os.memfd_create("zeterm-probe"), "w+b")


def marker(seq):
    return f"\033[H\033[48;2;93;{seq // 256};{seq % 256}m        \033[0m".encode()


# Expected terminal columns for whole graphemes, including emoji presentation.
WIDTHS = {
    "ab": 2, "中文": 4, "é": 1, "e\u0301": 1, "❤": 1,
    "❤️": 2, "👩": 2, "👩‍💻": 2, "🇨🇳": 2, "👍🏽": 2, "1️⃣": 2, "👨‍👩‍👧‍👧": 2,
}


def measure_widths():
    """Read the emulator's cursor position before painting a visible boundary."""
    widths = {}
    for sample in WIDTHS:
        os.write(1, f"A{sample}\033[6n".encode())
        report = bytearray()
        while not report.endswith(b"R") and len(report) < 32:
            report.extend(os.read(0, 1))
        # CPR is one-based; the left-hand ASCII guard occupies one column.
        width = int(report.split(b";")[1][:-1]) - 2
        widths[sample] = width
        os.write(1, f"\033[48;2;60;140;190mB\033[0m\033[18G{width} cells\r\n".encode())
    Path("widths.json").write_text(json.dumps(widths, ensure_ascii=False))
    os.write(1, b"\033[16;1H" + marker(0)[3:])
    os.read(0, 1)


def report_widths(page, args, home):
    actual = json.loads((home / "widths.json").read_text())
    failures = [s for s in WIDTHS if WIDTHS[s] != actual[s]]
    args.output.write_text(json.dumps(dict(expected=WIDTHS, actual=actual, failures=failures),
                                      ensure_ascii=False, indent=2) + "\n")
    for name in ["light", "dark"]:
        if name == "dark":
            page.mouse.click(800, 77)
            page.wait_for_timeout(600)
        page.screenshot(path=str(args.output.with_suffix(f".{name}.png")),
                        clip=dict(x=0, y=0, width=1050, height=420))
    page.keyboard.press("q")
    if failures:
        raise SystemExit(f"Column mismatch: {failures}")


def measure_paste():
    """Compare synthetic input in memory only, including cancellation and mode changes."""
    if Path("exit-now").exists():
        os.write(1, marker(6))
        if os.read(0, 1) == b"x":
            os.write(1, marker(7))
        os.read(0, 1)
        return
    if os.getenv("CHECK_FIND"):
        os.write(1, b"NEEDLE old\r\n" + b"empty\r\n" * 240
                 + b"needle new\r\n" + b"more\r\n" * 100 + marker(0))
    else:
        os.write(1, marker(0) + b"\033[3;1Hfirst\r\nsecond")
    for seq, expected in enumerate((b"x", b"\033[200~first\rsecond\033[201~", b"first\rsecond", b"first"), 1):
        received = bytearray()
        while len(received) < len(expected):
            chunk = os.read(0, len(expected) - len(received))
            if not chunk:
                raise RuntimeError("PTY closed before paste")
            received.extend(chunk)
        if received != expected:
            raise RuntimeError(f"Unexpected paste at checkpoint {seq}")
        mode = b"\033[?2004h" if seq == 1 else b"\033[?2004l"
        os.write(1, mode + marker(seq))
    if os.read(0, 1) == b"q":
        os.write(1, marker(5))
    deadline = time.monotonic() + 10
    while not Path("exit-now").exists() and time.monotonic() < deadline:
        time.sleep(0.05)


def check_find(page, args):
    """Search historical rows, recover from a bad pattern and resume raw input."""
    def shot(name):
        page.wait_for_timeout(600)
        return page.screenshot(path=str(args.output.with_suffix(f".{name}.png")),
                               clip=dict(x=0, y=0, width=1050, height=710))

    key = page.keyboard.press
    key("Control+Shift+p")
    page.wait_for_timeout(650)
    page.keyboard.type("find in", delay=70)
    page.wait_for_timeout(450)
    key("Enter")
    shot("panel")
    page.keyboard.type("needle", delay=60)
    shot("exact")
    page.mouse.click(775, 105)
    shot("case")
    page.mouse.click(810, 105)
    page.wait_for_timeout(350)
    page.mouse.click(632, 116)
    key("Control+a")
    page.keyboard.type("n[e]+dle", delay=60)
    first = shot("regex")
    key("Enter")
    second = shot("next")
    # The first match is on the first line. The next one is 241 rows later.
    region = [25, 70, 90, 335]
    assert painted_colors(page, first, region) != painted_colors(page, second, region)
    page.keyboard.type("[")
    invalid = shot("invalid")
    page.keyboard.press("Backspace")
    recovered = shot("recovered")
    region = [826, 87, 85, 36]
    assert painted_colors(page, invalid, region) != painted_colors(page, recovered, region)
    key("Escape")
    shot("closed")
    key("x")
    page.wait_for_function("window.seq === 1", timeout=5000)
    shot("resumed")
    args.output.write_text(json.dumps(dict(history=True, recovered=True, input=True)) + "\n")


def check_drag(page, args, home):
    """Exercise the GTK hit bands, tab strip and visible split tree."""

    def shot(name):
        page.wait_for_timeout(600)
        page.screenshot(path=str(args.output.with_suffix(f".{name}.png")),
                        clip=dict(x=0, y=0, width=1050, height=710))

    def click(x):
        page.mouse.move(x, 36)
        page.wait_for_timeout(250)
        page.mouse.click(x, 36, delay=150)

    def drag(start, end, name, cancel=False):
        page.mouse.move(*start)
        page.wait_for_timeout(200)
        page.mouse.down()
        page.mouse.move(*end, steps=20)
        shot(name)
        if cancel:
            page.keyboard.press("Escape")
            page.wait_for_timeout(350)
        page.mouse.up()
        page.wait_for_timeout(250)
        page.mouse.move(410, 35)
        page.wait_for_timeout(500)

    shot("shell")
    click(715)
    shot("right")
    drag((526, 399), (630, 399), "drag")
    click(750)
    shot("down")
    before = committed_layout(page, home, 3, [1, 2, 3])
    assert before["ids"] == [1, 2, 3] and before["selected"] == 3
    root = before["groups"][0]["Cut"]
    assert root["axis"] == "Horizontal" and 0.59 < root["ratio"] < 0.61
    inner = root["children"][1]["Cut"]
    assert inner["axis"] == "Vertical" and inner["ratio"] == 0.5
    assert root["children"][0] == {"Leaf": 1} and inner["children"] == [{"Leaf": 2}, {"Leaf": 3}]
    if args.spaces:
        click(35)
        shot("home")
        page.mouse.click(62, 136)
        shot("workspace")
        assert page.evaluate("""() => [...document.querySelectorAll('div')].some(el => {
            const box = el.getBoundingClientRect();
            return el.style.backgroundColor === 'rgb(93, 0, 0)' && box.x > 600 && box.y > 380;
        })""")
        page.keyboard.press("Control+Shift+h")
        shot("keyboard")
        if args.rapid_spaces:
            # Keep the interval shorter than the 120 ms entrance. The final
            # page must remain interactive, followed by the original PTY.
            for y in (180, 644, 224, 92) * 3:
                page.mouse.click(62, y)
                page.wait_for_timeout(65)
            shot("settled")
        page.mouse.move(62, 180)
        shot("hover")
        page.mouse.down()
        shot("pressed")
        page.mouse.up()
        shot("assets")
        page.mouse.click(193, 329)
        shot("groups")
        page.mouse.click(62, 644)
        shot("preferences")
        page.mouse.click(180, 180)
        page.keyboard.type("font")
        shot("filter")
        page.mouse.click(62, 224)
        shot("files")
        page.mouse.click(62, 644)
        shot("settings")
        page.keyboard.press("Escape")
        shot("back")
        committed_layout(page, home, 3, before["ids"], expected=before)
        page.keyboard.press("x")
        # Gray UI surfaces also have red=93. Require the exact PTY marker
        # in the selected bottom-right pane, not the global sequence maximum.
        page.wait_for_function("""() => [...document.querySelectorAll('div')].some(el => {
            if (el.style.backgroundColor !== 'rgb(93, 0, 1)') return false;
            const box = el.getBoundingClientRect();
            return box.x > 600 && box.y > 380 && box.width > 0;
        })""", timeout=5000)
        shot("resumed")
        args.output.write_text(json.dumps(before, indent=2) + "\n")
        return
    if args.tab_close:
        tokens = json.loads((Path(__file__).resolve().parents[1] / "theme.json").read_text())["cssVars"]
        danger = int(tokens["dark" if args.dark else "light"]["destructive"][1:], 16)

        def dialog(name, visible):
            deadline = time.monotonic() + 6
            while True:
                png = page.screenshot(clip=dict(x=0, y=0, width=1050, height=710))
                colors = painted_colors(page, png, [250, 150, 560, 400])
                if (colors.get(str(danger), 0) > 500) == visible:
                    args.output.with_suffix(f".{name}.png").write_bytes(png)
                    return
                if time.monotonic() >= deadline:
                    raise RuntimeError(f"Unexpected close dialog state: {name}")
                page.wait_for_timeout(80)

        page.mouse.move(180, 84, steps=6)
        shot("hover")
        page.mouse.move(154, 84, steps=9)
        page.wait_for_timeout(450)
        page.mouse.click(154, 84, delay=120)
        dialog("confirm", True)
        page.keyboard.press("Escape")
        dialog("cancel", False)
        before["selected"] = 2
        committed_layout(page, home, 2, before["ids"], expected=before)
        page.mouse.click(180, 84, button="middle", delay=120)
        dialog("middle", True)
        # A keyboard focus move must never draw a contrasting outer edge on
        # either button. Sample the band above them, clear of both labels.
        def check_focus(name):
            shot(name)
            png = args.output.with_suffix(f".{name}.png").read_bytes()
            band = painted_colors(page, png, [526, 372, 140, 5])
            surface = painted_colors(page, png, [526, 364, 140, 5])
            assert band == surface, f"Unexpected dialog button outline: {name}"

        check_focus("cancel-focus")
        page.keyboard.press("Tab")
        check_focus("close-focus")
        page.mouse.click(636, 393, delay=120)
        dialog("dismissed", False)
        root["children"][1] = {"Leaf": 3}
        before.update(ids=[1, 3], selected=3)
        committed_layout(page, home, 3, before["ids"], expected=before)
        shot("removed")
        page.keyboard.press("Control+Shift+p")
        page.wait_for_timeout(550)
        page.keyboard.type("reopen", delay=80)
        page.wait_for_timeout(450)
        page.keyboard.press("Enter")
        before.update(ids=[1, 4, 3], selected=4)
        committed_layout(page, home, 4, before["ids"], expected=before)
        shot("reopened")
        args.output.write_text(json.dumps(before, indent=2) + "\n")
        print("Hover, cancel, middle-click, sibling focus and dormant reopen OK")
        return
    if args.tab_lifecycle:
        def command(query):
            page.keyboard.press("Control+Shift+p")
            page.wait_for_timeout(550)
            page.keyboard.type(query, delay=60)
            page.wait_for_timeout(400)
            page.keyboard.press("Enter")
            page.wait_for_timeout(500)

        command("rename tab")
        page.keyboard.type("Build logs", delay=70)
        shot("editing")
        page.keyboard.press("Enter")
        shot("renamed")
        command("pin tab")
        shot("pinned")
        before.update(ids=[3, 1, 2], names={"3": "Build logs"}, pinned=1)
        committed_layout(page, home, 3, before["ids"], expected=before)
        drag((82, 84), (219, 84), "blocked")
        assert committed_layout(page, home, 3, before["ids"]) == before
        command("unpin tab")
        del before["pinned"]
        committed_layout(page, home, 3, before["ids"], expected=before)
        drag((82, 84), (220, 84), "moving")
        before["ids"] = [1, 3, 2]
        committed_layout(page, home, 3, before["ids"], expected=before)
        shot("reordered")
        args.output.write_text(json.dumps(before, indent=2) + "\n")
        print("Rename, pin, boundary, unpin and reorder OK")
        return
    if args.dock:
        # Focus the previously inactive first tab by its menu. Restoring must
        # recover both cuts, rather than rebuild the sessions.
        page.mouse.click(74, 84, button="right")
        shot("context")
        page.mouse.click(139, 144, delay=100)
        shot("focus")
        page.keyboard.press("Control+Shift+Enter")
        shot("restore")
        before["selected"] = 1
        committed_layout(page, home, 1, before["ids"], expected=before)
        drag((630, 300), (698, 300), "snap")
        shot("snapped")
        snapped = committed_layout(page, home, 1, before["ids"])
        assert abs(snapped["groups"][0]["Cut"]["ratio"] - 2 / 3) < 1e-6
        drag((178, 84), (320, 147), "edge")
        shot("docked")
        root = snapped["groups"][0]["Cut"]
        inner = root["children"][1]
        inner["Cut"]["children"] = [{"Leaf": 2}, {"Leaf": 1}]
        root["children"] = [inner, {"Leaf": 3}]
        committed_layout(page, home, 1, before["ids"], expected=snapped)
        args.output.write_text(json.dumps(snapped, indent=2) + "\n")
        print("Focus, restore, snap and edge docking OK")
        return
    drag((171, 84), (72, 84), "moving")
    before["ids"] = [2, 1, 3]
    assert committed_layout(page, home, 3, before["ids"]) == before
    drag((280, 84), (206, 240), "preview", cancel=True)
    assert committed_layout(page, home, 3, before["ids"]) == before
    drag((280, 84), (206, 240), "swap")
    shot("swapped")
    root["children"][0], inner["children"][1] = inner["children"][1], root["children"][0]
    committed_layout(page, home, 3, before["ids"], expected=before)
    args.output.write_text(json.dumps(before, indent=2) + "\n")
    print("Resize, reorder, Escape and swap OK")


def check_paste(page, args, home):
    def checkpoint(seq):
        page.wait_for_function("n => window.seq === n", arg=seq, timeout=4000)

    def copy_selection(multiline, capture=False):
        page.mouse.move(26, 128)
        page.mouse.down()
        page.mouse.move(82, 147 if multiline else 128, steps=18)
        page.mouse.up()
        page.wait_for_timeout(300)
        page.keyboard.press("Control+Shift+c")
        page.wait_for_timeout(300)
        if capture:
            page.screenshot(path=str(args.output.with_suffix(".selection.png")),
                            clip=dict(x=0, y=0, width=1050, height=260))
        page.mouse.click(400, 270)
        page.wait_for_timeout(400)

    copy_selection(True, capture=True)
    for seq, key in enumerate(("Control+Shift+v", "Shift+Insert", "Control+Shift+v"), 1):
        if seq == 3:
            page.mouse.move(679, 36)
            page.wait_for_timeout(250)
            page.mouse.click(679, 36, delay=150)
        else:
            page.keyboard.press(key)
        page.wait_for_timeout(550)
        variant = ("cancel", "bracketed", "plain")[seq - 1]
        if seq <= 2:
            page.screenshot(path=str(args.output.with_suffix(f".{variant}.png")),
                            clip=dict(x=0, y=0, width=1050, height=560))
        if seq == 1:
            page.keyboard.press("Escape")
            page.wait_for_timeout(400)
            page.keyboard.press("x")
        else:
            page.mouse.move(641, 400)
            page.wait_for_timeout(300)
            page.screenshot(path=str(args.output.with_suffix(f".{variant}.hover.png")),
                            clip=dict(x=330, y=260, width=390, height=230))
            page.mouse.down()
            page.wait_for_timeout(300)
            page.screenshot(path=str(args.output.with_suffix(f".{variant}.pressed.png")),
                            clip=dict(x=330, y=260, width=390, height=230))
            page.mouse.up()
        checkpoint(seq)
        page.wait_for_timeout(400)
    copy_selection(False)
    page.keyboard.press("Control+Shift+v")
    checkpoint(4)
    page.keyboard.press("q")
    checkpoint(5)
    copy_selection(True)
    page.keyboard.press("Control+Shift+v")
    page.wait_for_timeout(600)
    (home / "exit-now").touch()
    page.wait_for_timeout(900)
    page.keyboard.press("Control+Shift+l")
    checkpoint(6)
    page.keyboard.press("x")
    checkpoint(7)
    page.keyboard.press("q")
    print("Paste: cancel, focus, bracketed, plain, single-line, exit and reopen OK")


def check_large_paste(page, args):
    """200% GTK font scale: cancel a paste, narrow the window and close the shell."""
    def capture(name, width=840):
        page.wait_for_timeout(500)
        page.screenshot(path=str(args.output.with_suffix(f".{name}.png")),
                        clip=dict(x=0, y=0, width=width, height=710))

    page.mouse.move(26, 260)
    page.mouse.down()
    page.mouse.move(130, 300, steps=18)
    page.mouse.up()
    page.wait_for_timeout(300)
    page.keyboard.press("Control+Shift+c")
    page.wait_for_timeout(300)
    page.mouse.click(400, 270)
    page.wait_for_timeout(400)
    page.keyboard.press("Control+Shift+v")
    capture("wide", 1050)
    page.keyboard.press("Escape")
    page.wait_for_timeout(350)
    page.keyboard.press("x")
    page.wait_for_function("window.seq === 1", timeout=3500)
    page.mouse.click(770, 95)
    page.wait_for_timeout(500)
    page.mouse.move(1040, 693)
    page.mouse.down()
    page.wait_for_timeout(150)
    page.mouse.move(336, 581, steps=22)
    page.wait_for_timeout(200)
    page.mouse.up()
    page.wait_for_timeout(700)
    page.keyboard.press("Control+Shift+v")
    # Broadway exposes the GTK content allocation separately from the frame.
    def check_width(width):
        page.wait_for_function("""width => Array.from(document.querySelectorAll('div'))
            .some(el => el.offsetHeight === 568 && el.offsetWidth === width)""",
            arg=width, timeout=3000)
        print(f"GTK window allocation: {width} x 568")

    check_width(800)
    capture("minimum")
    page.keyboard.press("Escape")
    page.wait_for_timeout(400)
    page.mouse.click(700, 95)
    capture("close")
    page.mouse.click(490, 412)
    page.wait_for_timeout(400)
    capture("closed")
    page.mouse.move(815, 581)
    page.mouse.down()
    page.mouse.move(1039, 581, steps=12)
    page.mouse.up()
    check_width(1024)
    capture("restored", 1060)


def measure_zoom():
    """Only the explicit 'x' checkpoints should reach this raw-mode program."""
    sizes = []
    for seq in range(4):
        if seq and os.read(0, 1) != b"x":
            raise RuntimeError("A zoom shortcut leaked to the PTY")
        cols, rows = os.get_terminal_size(0)
        sizes.append([cols, rows])
        Path("sizes.json").write_text(json.dumps(sizes))
        os.write(1, marker(seq) + f"\033[{seq + 3};1H{cols} cols, {rows} rows".encode())
    os.read(0, 1)


def check_specimen(page, args, home):
    """Interactive theme/font preview over a real PTY. Only synthetic output."""
    press = page.keyboard.press
    storage = home / "default/storage.json"

    def capture(name):
        page.wait_for_timeout(460)
        return page.screenshot(path=str(args.output.with_suffix(f".{name}.png")),
                               clip=dict(x=0, y=0, width=1050, height=710))

    def choose(x, steps, name):
        page.mouse.click(x, 257)
        capture(name)
        for _ in range(steps):
            press("ArrowDown")
        press("Enter")
        page.wait_for_timeout(400)

    press("Control+,")
    capture("light")
    choose(470, 1, "themes")
    choose(715, 2, "fonts")
    capture("draft")
    prefs = json.loads(storage.read_text())
    assert "terminalPalette" not in prefs and "terminalFontFamily" not in prefs
    press("Escape")
    page.wait_for_timeout(550)
    press("Control+,")
    capture("discarded")
    choose(470, 1, "themes")
    choose(715, 2, "fonts")
    page.mouse.click(918, 430)
    capture("applied")
    prefs = json.loads(storage.read_text())
    assert prefs.get("terminalPalette") == "Dracula" and prefs.get("terminalFontFamily")
    page.mouse.click(911, 170)
    capture("dark")
    press("Escape")
    page.wait_for_timeout(650)
    png = capture("terminal")
    # Existing background swatches must change without new output.
    colors = painted_colors(page, png, [24, 116, 500, 300])
    for rgb in (0x282a36, 0xff5555, 0x50fa7b, 0xbd93f9):
        assert colors.get(str(rgb), 0) >= 250, (hex(rgb), colors.get(str(rgb), 0))
    press("x")
    page.wait_for_function("window.seq === 1", timeout=10000)
    answers = json.loads((home / "palette.json").read_text())["dark"]
    assert answers["10"] == "#F8F8F2" and answers["11"] == "#282A36"
    assert answers["4;4"] == "#BD93F9"
    press("Control+,")
    capture("reopened")
    page.mouse.click(804, 430)
    capture("defaults")
    page.mouse.click(918, 430)
    capture("reset")
    # NSH persists successive draft commits asynchronously.
    deadline = time.monotonic() + 5
    while True:
        prefs = json.loads(storage.read_text())
        if prefs.get("terminalPalette") == prefs.get("terminalFontFamily") == "":
            break
        if time.monotonic() >= deadline:
            raise RuntimeError("The reset was not persisted")
        page.wait_for_timeout(80)
    press("Escape")
    page.wait_for_timeout(450)
    press("q")
    args.output.write_text(json.dumps({"retained_colors": True, "osc": True,
                                      "reset": True, "draft_not_saved": True}) + "\n")


def check_settings(page, args, home):
    """The raw zoom fixture reports the grid after each return to the PTY."""
    key = page.keyboard.press

    def capture(name, width=1050):
        page.wait_for_timeout(480)
        page.screenshot(path=str(args.output.with_suffix(f".{name}.png")),
                        clip=dict(x=0, y=0, width=width, height=710))

    def checkpoint(seq):
        page.wait_for_timeout(650)
        key("x")
        page.wait_for_function("n => window.seq === n", arg=seq, timeout=4000)

    def resize(edge, target, width):
        page.mouse.move(edge, 693)
        page.mouse.down()
        page.wait_for_timeout(150)
        page.mouse.move(target, 693, steps=18)
        page.wait_for_timeout(200)
        page.mouse.up()
        page.wait_for_function("""width => Array.from(document.querySelectorAll('div'))
            .some(el => el.offsetHeight === 680 && el.offsetWidth === width)""",
            arg=width, timeout=3500)

    key("Control+Shift+l")
    page.wait_for_function("window.seq === 0", timeout=8000)
    key("Control+,")
    capture("light")
    page.mouse.move(963, 549)
    capture("hover")
    page.mouse.down()
    capture("press")
    page.mouse.up()
    page.wait_for_timeout(450)
    page.mouse.click(911, 170)
    capture("dark")
    key("Escape")
    checkpoint(1)
    capture("docked")
    resize(1040, 450, 800)
    key("Control+,")
    capture("compact", 840)
    key("Escape")
    checkpoint(2)
    resize(815, 1039, 1024)
    checkpoint(3)
    capture("restored")
    key("q")
    sizes = json.loads((home / "sizes.json").read_text())
    print("Settings PTY:", sizes)
    assert sizes[0][0] > sizes[1][0] >= 80 and sizes[2][0] >= 80 and sizes[3] == sizes[1]
    assert len({rows for _, rows in sizes}) == 1
    args.output.write_text(json.dumps(sizes) + "\n")


def check_zoom(page, args, home):
    for seq, action in enumerate(("larger", "smaller", "reset"), 1):
        if action == "larger":
            for _ in range(4):
                page.keyboard.press("Control+=")
        elif action == "smaller":
            page.mouse.click(800, 77)
            page.wait_for_timeout(450)
            page.keyboard.press("Control+-")
        else:
            page.keyboard.press("Control+Shift+p")
            page.wait_for_timeout(400)
            page.keyboard.type("reset", delay=60)
            page.wait_for_timeout(250)
            page.keyboard.press("Enter")
        page.wait_for_timeout(500)
        page.keyboard.press("x")
        page.wait_for_function("n => window.seq === n", arg=seq, timeout=5000)
        page.screenshot(path=str(args.output.with_suffix(f".{action}.png")),
                        clip=dict(x=0, y=0, width=1050, height=360))
    sizes = json.loads((home / "sizes.json").read_text())
    page.keyboard.press("q")
    args.output.write_text(json.dumps(sizes) + "\n")
    original, larger, smaller, reset = sizes
    if original != reset or not all(a < b < c for a, b, c in zip(larger, smaller, original)):
        raise RuntimeError(f"Unexpected zoom sizes: {sizes}")
    print("Zoom: PTY sizes and shortcut isolation OK", sizes)


def measure_palette():
    """Query every indexed color and the two defaults on the same live PTY."""
    colors = {}
    for seq, name in enumerate(("light", "dark")):
        if seq and os.read(0, 1) != b"x":
            raise RuntimeError("Missing theme-switch acknowledgement")
        answers = {}
        for code in ["10", "11", *(f"4;{i}" for i in range(256))]:
            os.write(1, f"\033]{code};?\007".encode())
            response = bytearray()
            while len(response) < 48 and not response.endswith(b"\007"):
                response.extend(os.read(0, 1))
            prefix = f"\033]{code};rgb:".encode()
            if not response.startswith(prefix) or not response.endswith(b"\007"):
                raise RuntimeError("Invalid palette response")
            channels = response[len(prefix):-1].split(b"/")
            if len(channels) != 3 or any(len(x) != 4 or x[:2] != x[2:] for x in channels):
                raise RuntimeError("Invalid RGB channels")
            answers[code] = "#" + "".join(x[:2].decode("ascii").upper() for x in channels)
        colors[name] = answers
        if not seq:
            # Print once. The existing runs must change theme without retransmission.
            os.write(1, b"\033[3;1HDefault   \033[7m Reverse \033[0m\r\n\r\n")
            for i in range(16):
                bg = 0 if i in (7, 15) else 15 if i == 0 else None
                pair = f"\033[48;5;{bg}m" if bg is not None else ""
                sample = f"{i:02}  \033[48;5;{i}m    \033[0m  {pair}\033[38;5;{i}mTerminal\033[0m"
                os.write(1, (sample + ("\r\n" if i % 2 else "      ")).encode())
            os.write(1, b"\r\n\033[38;5;42mIndex 42\033[0m   \033[38;2;180;80;120mTrue color\033[0m")
        Path("palette.json").write_text(json.dumps(colors))
        os.write(1, marker(seq))
    os.read(0, 1)


def painted_colors(page, png, region):
    import base64
    return page.evaluate("""async ([data, region]) => {
        const image = new Image();
        image.src = "data:image/png;base64," + data;
        await image.decode();
        const ctx = document.createElement("canvas").getContext("2d");
        ctx.canvas.width = image.width;
        ctx.canvas.height = image.height;
        ctx.drawImage(image, 0, 0);
        const pixels = ctx.getImageData(...region).data;
        const counts = {};
        for (let i = 0; i < pixels.length; i += 4) {
            const rgb = (pixels[i] << 16) | (pixels[i + 1] << 8) | pixels[i + 2];
            counts[rgb] = (counts[rgb] || 0) + 1;
        }
        return counts;
    }""", [base64.b64encode(png).decode("ascii"), region])


def check_swatch_pixels(page, png, tokens):
    """Check existing painted swatches, independent of the OSC reply path."""
    counts = painted_colors(page, png, [24, 116, 500, 300])
    # Each four-cell background measures roughly 32 x 20 pixels. Requiring
    # a solid area avoids passing on a few antialiased glyph-edge pixels.
    for role in ["terminal", "terminal-text", *(f"ansi-{i}" for i in range(16))]:
        rgb = int(tokens[role][1:], 16)
        if counts.get(str(rgb), 0) < 250:
            raise RuntimeError(f"Missing painted swatch for {role} ({tokens[role]})")


def report_palette(page, args, home):
    tokens = json.loads((Path(__file__).resolve().parents[1] / "theme.json").read_text())["cssVars"]
    for name in ("light", "dark"):
        if name == "dark":
            page.mouse.click(800, 77)
            page.wait_for_timeout(600)
            page.keyboard.press("x")
            page.wait_for_function("window.seq === 1", timeout=10000)
        png = page.screenshot(path=str(args.output.with_suffix(f".{name}.png")),
                              clip=dict(x=0, y=0, width=1050, height=460))
        check_swatch_pixels(page, png, tokens[name])
    page.keyboard.press("q")
    colors = json.loads((home / "palette.json").read_text())
    args.output.write_text(json.dumps(colors, indent=2) + "\n")
    for name in ("light", "dark"):
        expected = {"10": tokens[name]["terminal-text"], "11": tokens[name]["terminal"]}
        expected.update({f"4;{i}": tokens[name][f"ansi-{i}"] for i in range(16)})
        levels = [0, 95, 135, 175, 215, 255]
        extended = [f"#{r:02X}{g:02X}{b:02X}" for r in levels for g in levels for b in levels]
        extended.extend("#" + f"{v:02X}" * 3 for v in range(8, 239, 10))
        expected.update({f"4;{i}": value for i, value in enumerate(extended, 16)})
        wrong = [code for code, value in expected.items() if colors[name].get(code) != value]
        if wrong:
            raise RuntimeError(f"{name} palette mismatch: {wrong}")
    print("OSC 4/10/11: 258 colors per theme OK")


def check_composition():
    """Match only the synthetic test string; never persist input bytes."""
    expected = "中文é\r\x7f\x1b!".encode()
    received = bytearray()
    os.write(1, marker(0) + b"\r\n")
    while len(received) < len(expected):
        received.extend(os.read(0, 32))
        if not expected.startswith(received):
            os.write(1, marker(2))
            break
    else:
        os.write(1, marker(1) + b"\r\n" + "中文é".encode())
    os.read(0, 1)


def compose(page, args):
    for code, key in [("61", "Escape"), ("4e2dd", "Enter"), ("6587", "Space"), ("00e9", "Enter")]:
        page.keyboard.press("Control+Shift+u")
        page.keyboard.type(code, delay=60)
        if code == "4e2dd":
            page.keyboard.press("Backspace")
        page.keyboard.press(key)
    for key in ["Enter", "Backspace", "Escape", "!"]:
        page.keyboard.press(key)
    page.wait_for_function("window.seq > 0", timeout=3000)
    page.screenshot(path=str(args.output.with_suffix(".png")))
    if page.evaluate("window.seq") != 1:
        raise RuntimeError("Unexpected PTY input during composition")
    page.keyboard.press("q")
    print("GTK preedit commit, edit, cancel and ordinary Return/Backspace/Escape: OK")


def color_bands(index, tail):
    """Isolate repainting backgrounds under stable, selectable glyphs."""
    bar = f"\033[48;2;64;{index%128+80};150m".encode() + "中文 café ".encode() + b"."*100 + b"\033[0m"
    rows = b"".join(f"\033[{r};1H".encode() + bar for r in range(2, 41))
    return (rows * 2).ljust(16384 - len(tail), b"\0") + tail


def fixture():
    """Only synthetic data on an isolated PTY. Never open a user's shell."""
    tty.setraw(0)
    if os.getenv("CHECK_TOUR"):
        Path("tour-shell").touch()
        os.write(1, b"Local shell ready")
        if os.read(0, 1) == b"x":
            Path("tour-input").touch()
            os.read(0, 1)
        return
    if os.getenv("CHECK_SWITCH"):
        if Path("primary").exists():
            os.write(1, marker(65535))
            if os.read(0, 1) == b"q" and os.get_terminal_size(0) == (144, 40):
                Path("secondary-ok").touch()
            return
        Path("primary").touch()
    if os.getenv("CHECK_LIFECYCLE"):
        return lifecycle_shell()
    if os.getenv("CHECK_LAYOUT"):
        return layout_shell()
    if os.getenv("CHECK_TABS"):
        return tab_shell()
    if os.getenv("CHECK_WORKSPACE"):
        return workspace_shell()
    if os.getenv("CHECK_PASTE"):
        return measure_paste()
    if os.getenv("CHECK_ZOOM"):
        return measure_zoom()
    if os.getenv("CHECK_PALETTE"):
        return measure_palette()
    if os.getenv("CHECK_WIDTHS"):
        return measure_widths()
    if os.getenv("CHECK_COMPOSE"):
        return check_composition()
    if os.getenv("CHECK_QUICK_OPEN") and Path("reopen").exists():
        os.write(1, marker(3))
        if os.read(0, 1) == b"x":
            os.write(1, marker(4))
        os.read(0, 1)
        return
    os.write(1, marker(0))
    seq = 0
    while (key := os.read(0, 1)) == b"x":
        if not os.getenv("CHECK_QUICK_OPEN"):
            assert os.get_terminal_size(0) == (144, 40)
        seq += 1
        os.write(1, marker(seq))
    if os.getenv("CHECK_QUICK_OPEN") and key == b"q":
        Path("reopen").touch()
        os.write(1, b"\033[?1049h\033[?2004h\033]0;unfinished")
        return
    if key != b"s":
        return
    if os.getenv("CHECK_SWITCH") and os.get_terminal_size(0) != (144, 40):
        raise RuntimeError("Wrong switch fixture size")
    row = "\033[38;2;120;130;140m中文 café\033[0m".encode().ljust(62, b".") + b"\r\n"
    start = time.monotonic()
    for index in range(1, int(os.environ["BLOCKS"]) + 1):
        tail = marker(seq + index)
        if os.getenv("CHECK_BANDS"):
            block = color_bands(index, tail)
        else:
            head = b"\033[40;1H"
            # Repeat the sequence within the block: a read boundary may fall
            # between the last row and the cursor-home escape.
            stripe = tail[3:] + b"\r\n"
            payload = (row * 15 + stripe.rjust(64)) * 15 + row * 15
            block = head + payload + f"{index:05}".encode().ljust(64 - len(head) - len(tail)) + tail
        assert len(block) == 16384
        view = memoryview(block)
        while view:
            view = view[os.write(1, view):]
        time.sleep(max(0, start + index / 64 - time.monotonic()))
    Path("elapsed").write_text(str(time.monotonic() - start))
    os.write(1, b"\033[6n")
    reply = bytearray()
    while len(reply) < 6:
        reply.extend(os.read(0, 6 - len(reply)))
    if reply == b"\033[1;9R":
        Path("cursor-ok").touch()
    os.read(0, 1)


# Each sequence number is encoded in the background of the first eight cells.
# Compare timestamps on one clock, without including Playwright's command round trip.
OBSERVE = """
() => {
    window.samples = [];
    window.seq = -1;
    let keyTime = null;
    window.addEventListener('keydown', e => {
        if (e.key === 'x') keyTime = performance.now();
    }, true);
    function frame() {
        let latest = window.seq;
        for (const el of document.querySelectorAll('div[style*="rgb(93,"]')) {
            const [r,g,b] = el.style.backgroundColor.match(/\\d+/g)?.map(Number) || [];
            const n = g * 256 + b;
            if (r !== 93 || n <= window.seq || !el.getClientRects().length) continue;
            latest = Math.max(latest, n);
        }
        if (latest > window.seq) {
            const n = latest;
            const now = performance.now();
            window.samples.push([n, now, keyTime === null ? null : now - keyTime]);
            keyTime = null;
            window.seq = n;
        }
        requestAnimationFrame(frame);
    }
    requestAnimationFrame(frame);
}
"""


def percentile(times, fraction):
    return round(sorted(times)[math.ceil(len(times) * fraction) - 1], 3)


def lifecycle_shell():
    """Exit independently while GTK is asking whether to close this PTY."""
    if Path("reopened").exists():
        raise RuntimeError("Unexpected extra launch")
    if Path("exit-during-dialog").exists():
        Path("reopened").touch()
        os.write(1, marker(2))
        if os.read(0, 1) != b"y":
            raise RuntimeError("Stale input after reopen")
        os.write(1, marker(3))
        if os.read(0, 1) == b"q":
            Path("finished").touch()
        return
    os.write(1, marker(0))
    if os.read(0, 1) != b"x":
        raise RuntimeError("Cancel leaked keys to PTY")
    os.write(1, marker(1))
    deadline = time.monotonic() + 10
    while not Path("exit-during-dialog").exists():
        if time.monotonic() >= deadline:
            raise RuntimeError("Missing exit checkpoint")
        time.sleep(.02)
    raise SystemExit(7)


def check_lifecycle(page, args, home):
    key = page.keyboard.press

    tokens = json.loads((Path(__file__).resolve().parents[1] / "theme.json").read_text())["cssVars"]
    danger = int(tokens["light"]["destructive"][1:], 16)

    def capture(name):
        page.wait_for_timeout(600)
        png = page.screenshot(path=str(args.output.with_suffix(f".{name}.png")),
                              clip=dict(x=0, y=0, width=1090, height=710))
        # The modal has a solid destructive button. The toolbar only uses colored ink.
        colors = painted_colors(page, png, [250, 150, 560, 400])
        if (colors.get(str(danger), 0) > 500) != (name in ("cancel", "confirming")):
            raise RuntimeError(f"Unexpected close dialog state: {name}")

    page.mouse.click(950, 77)
    capture("cancel")
    key("Escape")
    page.wait_for_timeout(400)
    key("x")
    page.wait_for_function("window.seq === 1", timeout=3000)
    page.mouse.click(950, 77)
    capture("confirming")
    (home / "exit-during-dialog").touch()
    capture("exited")
    assert not (home / "reopened").exists()
    page.mouse.click(950, 77)
    page.wait_for_function("window.seq === 2", timeout=5000)
    key("y")
    page.wait_for_function("window.seq === 3", timeout=3000)
    capture("reopened")
    key("q")
    capture("finished")
    assert (home / "finished").exists()
    print("Close cancellation, exit during confirmation and new PTY input OK")


def layout_shell():
    """Each raw PTY accepts only its assigned synthetic checkpoints, in order."""
    restored = Path("restart").exists()
    phase, order = ("new", "cabd") if restored else ("old", "abcd")
    name = order[len(list(Path().glob(phase + "-*.started")))]
    prefix = f"{phase}-{name}"
    Path(prefix + ".started").touch()
    os.write(1, f"{phase} {name.upper()}\r\n".encode())
    for token in (name, name.upper()):
        if os.read(0, 1) != token.encode():
            raise RuntimeError("Stray input or wrong pane")
        cols, rows = os.get_terminal_size(0)
        os.write(1, f"{token} {cols} x {rows}\r\n".encode())
        Path(prefix + "." + token).write_text(json.dumps([cols, rows]))
    if os.read(0, 1) != b"q":
        raise RuntimeError("Unexpected input at exit")
    Path(prefix + ".exit").touch()


def committed_layout(page, home, selected, ids=(1, 2, 3, 4), expected=None):
    """Wait for both creation and updates of the asynchronous NSH snapshot."""
    deadline = time.monotonic() + 8
    layout = {}
    while True:
        stored = next(home.rglob("storage.json"), None)
        if stored:
            try:
                raw = stored.read_text()
                assert str(home) not in raw and "old A" not in raw and "new C" not in raw
                layout = json.loads(json.loads(raw).get("localLayoutV1", "{}"))
            except (FileNotFoundError, json.JSONDecodeError):
                layout = {}
            if (layout.get("ids") == list(ids) and layout.get("selected") == selected
                    and (expected is None or layout == expected)):
                return layout
        if time.monotonic() >= deadline:
            raise RuntimeError(f"Layout not committed: {len(layout.get('ids', []))} panes, "
                               f"selected {layout.get('selected')}")
        page.wait_for_timeout(40)


def check_large_activity(page, args, home, app):
    """Reopen the saved four-pane layout and reach the last item by keyboard."""
    page.wait_for_timeout(2500)
    page.mouse.move(1056, 693)
    page.mouse.down()
    page.mouse.move(410, 693, steps=16)
    page.mouse.up()
    page.wait_for_timeout(650)
    key = page.keyboard.press
    key("Control+Shift+i")
    page.wait_for_timeout(500)
    for _ in range(4):
        key("Tab")
        page.wait_for_timeout(120)
    page.screenshot(path=str(args.output.with_suffix(".large-focus.png")),
                    clip=dict(x=0, y=0, width=1090, height=710))
    key("Enter")
    committed_layout(page, home, 4)
    page.wait_for_timeout(450)
    assert not any(p.read_text().strip() for p in Path(f"/proc/{app.pid}/task").glob("*/children"))
    page.screenshot(path=str(args.output.with_suffix(".large-selected.png")),
                    clip=dict(x=0, y=0, width=1090, height=710))


def large_fonts(home, env):
    config = home / "gtk-4.0"
    config.mkdir(exist_ok=True)
    (config / "settings.ini").write_text("[Settings]\ngtk-xft-dpi=196608\n")
    env["XDG_CONFIG_HOME"] = str(home)


def check_layout(page, args, home, app, restored):
    key = page.keyboard.press
    phase = "new" if restored else "old"

    def capture(label):
        page.wait_for_timeout(450)
        page.screenshot(path=str(args.output.with_suffix(f".{label}.png")),
                        clip=dict(x=0, y=0, width=1090, height=710))

    def expect(name):
        path = home / f"{phase}-{name}"
        deadline = time.monotonic() + 4
        while not path.exists():
            if time.monotonic() > deadline:
                capture("failure")
                raise RuntimeError(f"Missing layout checkpoint: {name}")
            page.wait_for_timeout(40)
        return path

    def select(name):
        page.mouse.click(*dict(a=(203, 235), b=(771, 246), c=(225, 538), d=(779, 530))[name])
        page.wait_for_timeout(320)

    def opened(name):
        expect(name + ".started")
        page.wait_for_timeout(400)
        key(name)
        expect(name + "." + name)

    page.wait_for_timeout(2500)
    if not restored:
        key("Control+Shift+l")
        opened("a")
        key("Control+Shift+d")
        opened("b")
        select("a")
        key("Control+Shift+e")
        opened("c")
        select("b")
        key("Control+Shift+e")
        opened("d")
        for start, end in [((526, 312), (628, 312)), ((295, 422), (295, 367))]:
            page.mouse.move(*start)
            page.mouse.down()
            page.mouse.move(*end, steps=14)
            page.mouse.up()
            page.wait_for_timeout(650)
    else:
        capture("waiting")
        key("Control+Shift+i")
        capture("dormant")
        page.mouse.click(477, 216)
        page.wait_for_timeout(450)
        key("Control+Shift+i")
        capture("dormant-a")
        for _ in range(3):
            key("Tab")
            page.wait_for_timeout(90)
        key("Enter")
        page.wait_for_timeout(500)
        assert not list(home.glob("new-*.started"))
        assert not any(f.read_text().strip() for f in Path(f"/proc/{app.pid}/task").glob("*/children"))
        key("Enter")
        opened("c")
        capture("selected")
        for name, x, y in [("a", 324, 270), ("b", 846, 297), ("d", 846, 568)]:
            page.mouse.click(x, y)
            opened(name)
    # The native title bar insets can differ on a cold vs restored window.
    # Compare the PTYs at exactly the same constrained content width.
    edge = 1056 if restored else 1040
    page.mouse.move(edge, 693)
    page.mouse.down()
    page.mouse.move(410, 693, steps=16)
    page.mouse.up()
    page.wait_for_timeout(750)
    grids = {}
    for name in "abdc":
        select(name)
        page.keyboard.type(name.upper())
        grids[name] = json.loads(expect(name + "." + name.upper()).read_text())
    capture(phase)
    assert grids["a"][0] == grids["c"][0] > grids["b"][0] == grids["d"][0]
    assert grids["a"][1] < grids["b"][1] == grids["d"][1] < grids["c"][1]
    layout = committed_layout(page, home, 3)
    assert set(layout) == {"ids", "selected", "groups"}
    if restored:
        page.mouse.click(580, 77)
        capture("dark")
        key("Control+Shift+i")
        capture("activity")
        for name, y in [("d",395), ("b",280), ("a",222), ("c",340)]:
            page.mouse.click(338, y)
            page.wait_for_timeout(400)
            key("q")
            expect(name + ".exit")
            if name != "c":
                page.wait_for_timeout(350)
                key("Control+Shift+i")
                capture("after-" + name)
        capture("exited")
        assert not any(f.read_text().strip() for f in Path(f"/proc/{app.pid}/task").glob("*/children"))
    return dict(layout=layout, grids=grids)


def tab_shell():
    """Two independent raw-mode programs. Store only dimensions and pass flags."""
    def expect(data):
        while data:
            chunk = os.read(0, len(data))
            if not chunk or not data.startswith(chunk):
                raise RuntimeError("Input reached the wrong PTY or was encoded incorrectly")
            data = data[len(chunk):]

    def wait_for(name):
        deadline = time.monotonic() + 15
        while not Path(name).exists():
            if time.monotonic() >= deadline:
                raise RuntimeError(f"Missing tab checkpoint: {name}")
            time.sleep(0.025)

    def size(name):
        Path(name).write_text(json.dumps(os.get_terminal_size(0)))

    if not Path("first").exists():
        Path("first").touch()
        os.write(1, b"Session A\033[3;1Hfirst")
        expect(b"a")
        Path("typed-a").touch()
        wait_for("second")
        os.write(1, b"\033[5;1HBackground reply\033[6n")
        expect(b"\033[5;17R")
        Path("answered").touch()
        wait_for("small")
        size("a-small")
        expect(b"first")
        os.write(1, b"\033[7;1HPlain paste OK")
        Path("plain").touch()
        expect(b"z")
        size("a-alone")
        os.write(1, b"\033[9;1HOnly A remains")
        expect(b"q")
        Path("done").touch()
    else:
        os.write(1, b"\033[?2004hSession B")
        Path("second").touch()
        expect(b"b\033[200~first\033[201~")
        os.write(1, b"\033[3;1HBracketed paste OK")
        Path("bracketed").touch()
        wait_for("small")
        size("b-small")
        expect(b"q")
        Path("b-exit").touch()
        raise SystemExit(7)


def check_selection_style(page, args):
    """Distinguish pointer selection from keyboard focus in the same picker."""
    def capture(name):
        page.wait_for_timeout(500)
        return page.screenshot(path=str(args.output.with_suffix(f".{name}.png")),
                               clip=dict(x=0, y=0, width=1050, height=710))

    # Sample straight edges away from text, rounded corners and the chevron.
    def edge(png, left):
        return painted_colors(page, png, [left - 3, 252, 3, 20])

    page.keyboard.press("Control+,")
    initial = capture("initial")
    page.mouse.click(638, 261)
    capture("menu")
    page.mouse.click(450, 345)
    page.mouse.move(210, 240)
    picked = capture("picked")
    assert edge(picked, 358) == edge(initial, 358), "Pointer selection changed the field edge"
    page.keyboard.press("Tab")
    keyboard = capture("keyboard")
    assert edge(keyboard, 678) == edge(initial, 678), "Keyboard focus changed the outer edge"
    assert painted_colors(page, keyboard, [900, 252, 12, 18]) != painted_colors(page, initial, [900, 252, 12, 18]), "Missing focus fill"
    assert edge(keyboard, 358) == edge(initial, 358), "Focus ring stayed on previous selection"
    page.mouse.click(638, 261)
    capture("checked")
    page.mouse.move(450, 383)
    capture("hover")
    page.mouse.down()
    capture("pressed")
    page.mouse.up()
    page.mouse.move(210, 240)
    changed = capture("changed")
    assert edge(changed, 358) == edge(initial, 358), "Pointer reselection left a ring"
    args.output.write_text(json.dumps({"pointer_edge_stable": True, "keyboard_fill": True}) + "\n")


def check_tabs(page, args, home):
    key = page.keyboard.press

    def capture(name):
        page.wait_for_timeout(500)
        page.screenshot(path=str(args.output.with_suffix(f".{name}.png")),
                        clip=dict(x=0, y=0, width=1050, height=710))

    def checkpoint(name):
        deadline = time.monotonic() + 5
        while not (home / name).exists():
            if time.monotonic() >= deadline:
                capture("failure")
                raise RuntimeError(f"Missing tab checkpoint: {name}")
            page.wait_for_timeout(40)

    key("Control+Shift+l")
    checkpoint("first")
    page.wait_for_timeout(500)
    key("a")
    checkpoint("typed-a")
    page.mouse.move(26, 128)
    page.mouse.down()
    page.mouse.move(82, 128, steps=18)
    page.mouse.up()
    page.wait_for_timeout(350)
    key("Control+Shift+c")
    page.wait_for_timeout(350)
    page.mouse.click(400, 270)
    page.wait_for_timeout(400)
    key({"right": "Control+Shift+d", "down": "Control+Shift+e"}.get(args.split, "Control+Shift+t"))
    checkpoint("second")
    checkpoint("answered")
    page.wait_for_timeout(500)
    key("b")
    key("Control+Shift+v")
    checkpoint("bracketed")
    capture("second")
    if args.split:
        down = args.split == "down"
        page.mouse.move(*((291, 399) if down else (526, 312)))
        page.mouse.down()
        page.mouse.move(*((291, 453) if down else (628, 312)), steps=15)
        page.mouse.up()
        capture("drag")
    page.mouse.move(1040, 683)
    page.mouse.down()
    page.wait_for_timeout(150)
    page.mouse.move(450, 581, steps=22)
    page.wait_for_timeout(200)
    page.mouse.up()
    page.wait_for_timeout(850)
    (home / "small").touch()
    checkpoint("a-small")
    checkpoint("b-small")
    if args.split:
        page.mouse.click(204, 286)
    else:
        key("Control+Tab")
    page.wait_for_timeout(500)
    key("Shift+Insert")
    checkpoint("plain")
    capture("first")
    if args.split:
        page.mouse.click(637, 489 if down else 294)
    else:
        page.mouse.click(180, 84)
    page.wait_for_timeout(500)
    key("q")
    checkpoint("b-exit")
    capture("exit")
    page.mouse.click(738, 84)
    page.wait_for_timeout(850)
    key("z")
    checkpoint("a-alone")
    capture("remaining")
    key("q")
    checkpoint("done")
    grids = {n: json.loads((home / n).read_text()) for n in ("a-small", "b-small", "a-alone")}
    print("Split" if args.split else "Tabs", "input, plain/bracketed paste, DSR, exit 7 and removal:", grids)
    a, b, alone = grids["a-small"], grids["b-small"], grids["a-alone"]
    if args.split == "down":
        assert alone[0] == a[0] == b[0]
        assert alone[1] > a[1] > b[1] > 0
        assert 2 <= alone[1] - a[1] - b[1] <= 5
    else:
        assert alone[1] > a[1] == b[1]
        if args.split:
            assert alone[0] > a[0] > b[0] > 0
            assert 0 <= alone[0] - a[0] - b[0] <= 5
        else:
            assert alone[0] == a[0] == b[0]
    args.output.write_text(json.dumps(grids) + "\n")


def workspace_shell():
    import signal
    if Path("grid.json").exists():
        os.write(1, marker(0))
        if os.read(0, 1) == b"x":
            os.write(1, marker(1))
            if os.read(0, 1) == b"q":
                Path("reopened").touch()
        return
    initial = os.get_terminal_size(0)
    resized = False

    def changed(*_):
        nonlocal resized
        resized = True

    signal.signal(signal.SIGWINCH, changed)
    os.write(1, marker(0))
    for seq in range(1, 5):
        if os.read(0, 1) != b"x" or resized or os.get_terminal_size(0) != initial:
            raise RuntimeError("Unexpected workspace input or resize")
        os.write(1, marker(seq))
    if os.read(0, 1) == b"q":
        Path("grid.json").write_text(json.dumps(initial))


def check_restored_workspace(page, args, home):
    """Reopen the persisted Recent entry using only the keyboard."""
    page.wait_for_timeout(2500)
    page.evaluate("window.seq = -1")
    for key in ("Control+Shift+b", "Tab", "ArrowDown", "ArrowDown", "Tab"):
        page.keyboard.press(key)
        page.wait_for_timeout(450)
    page.screenshot(path=str(args.output.with_suffix(".restored.png")),
                    clip=dict(x=0, y=0, width=1050, height=710))
    page.keyboard.press("Enter")
    page.wait_for_function("window.seq === 0", timeout=8000)
    page.keyboard.press("x")
    page.wait_for_function("window.seq === 1", timeout=4000)
    page.keyboard.press("q")
    page.wait_for_timeout(650)
    assert (home / "reopened").exists()
    print("Workspace restart: keyboard launch from Recent and PTY focus OK")


def check_workspace(page, args, home):
    key = page.keyboard.press

    def capture(name, delay=500):
        page.wait_for_timeout(delay)
        page.screenshot(path=str(args.output.with_suffix(f".{name}.png")),
                        clip=dict(x=0, y=0, width=840, height=600))

    page.mouse.move(1040, 693)
    page.mouse.down()
    page.mouse.move(336, 581, steps=22)
    page.mouse.up()
    page.wait_for_function("""Array.from(document.querySelectorAll('div'))
        .some(el => el.offsetHeight === 568 && el.offsetWidth === 800)""", timeout=3500)
    capture("home", 950)
    key("Control+Shift+b")
    capture("assets")
    page.mouse.move(117, 384)
    capture("hover")
    page.mouse.down()
    capture("pressed")
    page.mouse.up()
    page.wait_for_timeout(400)
    page.mouse.click(110, 221)
    capture("favorites")
    page.mouse.click(105, 342)
    page.wait_for_function("window.seq === 0", timeout=8000)
    for seq, (theme, pane) in enumerate((("light", "i"), ("light", "b"),
                                        ("dark", "i"), ("dark", "b")), 1):
        if seq == 3:
            page.mouse.click(568, 77)
            page.wait_for_timeout(700)
        key("Control+Shift+" + pane)
        page.wait_for_timeout(650)
        if pane == "b":
            key("Tab")
            page.wait_for_timeout(200)
            key("ArrowDown")
            page.wait_for_timeout(200)
            key("ArrowDown")
        capture(theme + (".pulse" if pane == "i" else ".recent"))
        key("Escape")
        page.wait_for_timeout(500)
        key("x")
        page.wait_for_function("n => window.seq === n", arg=seq, timeout=4000)
    key("q")
    capture("exit", 1000)
    print("Workspace: 4 focus returns, no SIGWINCH or stray input; PTY:", (home / "grid.json").read_text())


def check_guide(page, args):
    """Capture the disclosure and verify focus returns to the same raw PTY."""
    tokens = json.loads((Path(__file__).resolve().parents[1] / "theme.json").read_text())["cssVars"]

    def capture(state, delay=500):
        page.wait_for_timeout(delay)
        png = page.screenshot(path=str(args.output.with_suffix(f".{state}.png")),
                              clip=dict(x=0, y=0, width=1050, height=710))
        if state.endswith((".hover", ".pressed")):
            appearance, interaction = state.split(".")
            expected = tokens[appearance]["control-" + interaction]
            # A flat patch inside the Group row, between its label and disclosure.
            colors = painted_colors(page, png, [435, 298, 96, 16])
            if colors.get(str(int(expected[1:], 16))) != 96 * 16:
                raise RuntimeError(f"{state}: expected a solid {expected} row background")

    for seq, name in enumerate(("light", "dark"), start=1):
        if seq == 2:
            page.mouse.click(790, 77)
            page.wait_for_timeout(600)
        page.keyboard.press("Control+Shift+p")
        page.wait_for_timeout(900)
        page.keyboard.type("guide", delay=75)
        page.wait_for_timeout(550)
        page.keyboard.press("Enter")
        page.wait_for_timeout(650)
        page.mouse.move(315, 305)
        capture(name + ".hover")
        page.mouse.down()
        capture(name + ".pressed")
        page.mouse.up()
        capture(name + ".opening", 35)
        capture(name)
        page.mouse.click(305, 140)
        page.wait_for_timeout(400)
        page.mouse.click(390, 140)
        capture(name + ".compact")
        page.keyboard.press("Escape")
        page.wait_for_timeout(500)
        page.keyboard.press("x")
        page.wait_for_function("n => window.seq === n", arg=seq, timeout=3500)
    page.keyboard.press("q")
    capture("exited", 900)
    print("Guide: two returns to the same PTY; inspect captures for visual states")


def check_quick_open(page, args):
    """Start from the palette, then prove the overlay never sends its keys to the PTY."""
    page.keyboard.press("Control+Shift+p")
    page.wait_for_timeout(450)
    page.keyboard.press("Enter")
    page.wait_for_function("window.seq === 0", timeout=8000)
    for n in (1, 2):
        page.keyboard.press("Control+Shift+p")
        page.wait_for_timeout(400)
        page.keyboard.type("zzzz" if n == 1 else "terminal", delay=60)
        page.wait_for_timeout(250)
        page.screenshot(path=str(args.output.with_suffix(f".{n}.png")),
                        clip=dict(x=0, y=0, width=1050, height=480))
        if n == 1:
            page.keyboard.press("Escape")
            page.wait_for_timeout(200)
            page.keyboard.press("Escape")
        else:
            page.keyboard.press("Enter")
        page.wait_for_timeout(400)
        page.keyboard.press("x")
        page.wait_for_function("n => window.seq === n", arg=n, timeout=3000)
    page.keyboard.press("q")
    page.wait_for_timeout(600)
    page.keyboard.press("Control+Shift+p")
    page.wait_for_timeout(450)
    page.keyboard.press("Enter")
    page.wait_for_function("window.seq === 3", timeout=8000)
    page.keyboard.press("x")
    page.wait_for_function("window.seq === 4", timeout=3000)
    page.keyboard.press("q")
    print("Quick open: launch, cancel, return, PTY isolation and restart after unfinished OSC OK")


def resize_for_replay(page, extra_height=0):
    page.mouse.move(1040, 693)
    page.mouse.down()
    page.mouse.move(1267, 933 + extra_height, steps=12)
    page.mouse.up()
    page.wait_for_timeout(1000)


def measure_idle(page, args, home, app):
    """Check every Linux /bin/sh grid before sampling total process counters."""
    page.wait_for_timeout(3500)
    page.mouse.click(950, 77)
    page.wait_for_timeout(1300)
    count = args.idle_sessions
    for _ in range(count - 1):
        page.keyboard.press("Control+Shift+t")
        page.wait_for_timeout(400)
    resize_for_replay(page, 48 if count > 1 else 0)
    tasks = Path(f"/proc/{app.pid}/task")
    children = {int(pid) for f in tasks.glob("*/children") for pid in f.read_text().split()}
    if len(children) != count:
        raise RuntimeError(f"Expected {count} isolated shells, got {len(children)}")
    for shell in children:
        proc = Path(f"/proc/{shell}")
        if not (proc / "exe").samefile("/bin/sh") or not (proc / "cwd").samefile(home):
            raise RuntimeError("Expected an isolated /bin/sh")
        with (proc / "fd/0").open("rb", buffering=0) as terminal:
            size = os.get_terminal_size(terminal.fileno())
        if size != (144, 40):
            raise RuntimeError(f"Unexpected PTY size: {size}")

    ticks = os.sysconf("SC_CLK_TCK")
    page_mib = os.sysconf("SC_PAGE_SIZE") / 1048576

    def sample(pid):
        stat = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
        return (int(stat[11]) + int(stat[12])) / ticks, int(stat[21]) * page_mib

    page.wait_for_timeout(60000)
    start = time.monotonic()
    samples = []
    for i in range(61):
        if i:
            page.wait_for_timeout(5000)
        totals = [sum(values) for values in zip(*(sample(pid) for pid in children))]
        samples.append([round(time.monotonic() - start, 3), *sample(app.pid), *totals])
    duration = samples[-1][0] - samples[0][0]
    cpu = sum(samples[-1][j] - samples[0][j] for j in (1, 3)) * 100 / duration
    peak = max(row[2] + row[4] for row in samples)
    args.output.write_text(json.dumps(dict(size=size, sessions=count, samples=samples, cpu_pct=cpu,
                                          peak_mib=peak), indent=2) + "\n")
    print(f"Idle: {duration}s, CPU {cpu:.3f}%, RSS {peak:.3f} MiB (including shell)")
    page.keyboard.type("exit")
    page.keyboard.press("Enter")
    page.wait_for_timeout(800)


# Diagnostic only. Keep timestamps and lengths, never the Broadway payload.
OBSERVE_PACKETS = """
window.largeFrames = [];
const NativeSocket = window.WebSocket;
window.WebSocket = class extends NativeSocket {
    constructor(...args) {
        super(...args);
        this.addEventListener('message', ({data}) => {
            const bytes = data.byteLength ?? data.size;
            if (bytes >= 65536) window.largeFrames.push([performance.now(), bytes]);
        });
    }
};
"""


# Optional timing hooks for the isolated GTK 4 Broadway fixture. Match a large
# WebSocket message to its final consumed batch by identity, never by contents.
DISPLAY_TIMINGS = """
() => {
    const arrivals = new WeakMap(), batches = new WeakMap();
    const message = window.handleMessage, parse = window.handleCommands;
    const paint = window.handleDisplayCommands;
    if (![message, parse, paint].every(fn => typeof fn === 'function'))
        throw Error('Unsupported Broadway command dispatcher');
    window.displayTimings = [];
    window.handleMessage = function(buffer) {
        if (buffer.byteLength >= 65536)
            arrivals.set(buffer, performance.now());
        return message.apply(this, arguments);
    };
    window.handleCommands = function(cmd, batch) {
        const start = performance.now();
        const done = parse.apply(this, arguments);
        const arrival = arrivals.get(cmd.arraybuffer);
        if (done && arrival !== undefined) {
            const rows = batches.get(batch) || [];
            rows.push([arrival, start, performance.now()]);
            batches.set(batch, rows);
        }
        return done;
    };
    window.handleDisplayCommands = function(batch) {
        const start = performance.now();
        const result = paint.apply(this, arguments);
        const end = performance.now();
        for (const row of batches.get(batch) || [])
            window.displayTimings.push([...row, start, end]);
        return result;
    };
}
"""


def check_switch(page, args, home, log):
    """Time Ctrl+Tab to a visible marker from the other PTY on one browser clock."""
    key = page.keyboard.press
    key("Control+Shift+t")
    page.wait_for_function("window.seq === 0", timeout=8000)
    key("Control+Shift+t")
    page.wait_for_function("window.seq === 65535", timeout=8000)
    resize_for_replay(page, 48)
    key("Control+Tab")
    page.wait_for_timeout(600)
    page.evaluate(r"""() => {
        window.switches = [];
        let start = null;
        window.addEventListener('keydown', e => {
            if (e.key === 'Tab' && e.ctrlKey) start = performance.now();
        }, true);
        function frame() {
            if (start !== null) {
                const target = window.switches.length % 2 === 0;
                for (const el of document.querySelectorAll('div[style*="rgb(93,"]')) {
                    const [r,g,b] = el.style.backgroundColor.match(/\d+/g)?.map(Number) || [];
                    const n = g * 256 + b;
                    if (r !== 93 || !n || (n === 65535) !== target) continue;
                    if (!el.checkVisibility({visibilityProperty:true,opacityProperty:true})) continue;
                    const rect = el.getBoundingClientRect();
                    if (rect.width < 1 || rect.height < 1 || rect.y < 145 || rect.y > 225) continue;
                    const end = performance.now();
                    window.switches.push([n,start,end]);
                    start = null;
                    break;
                }
            }
            requestAnimationFrame(frame);
        }
        requestAnimationFrame(frame);
    }""")
    start = time.monotonic()
    key("s")
    for i in range(100):
        target = start + (i + .5) * args.seconds / 100
        page.wait_for_timeout(max(0, (target - time.monotonic()) * 1000))
        key("Control+Tab")
        page.wait_for_function("n => window.switches.length === n", arg=i+1, timeout=3000)
    if (home / "elapsed").exists():
        args.output.with_suffix(".overrun.json").write_text(json.dumps(dict(
            textures="datauri" if args.data_uri else "blob", samples=page.evaluate("window.switches"), seconds=float((home / "elapsed").read_text())
        )) + "\n")
        raise RuntimeError("Not all switches overlapped the stream")
    for _ in range(500):
        if (home / "cursor-ok").exists():
            break
        page.wait_for_timeout(40)
    else:
        raise RuntimeError("Missing final DSR reply")
    last = args.seconds * 64
    page.wait_for_function(r"""n => Array.from(document.querySelectorAll('div[style*="rgb(93,"]'))
        .some(el => el.style.backgroundColor === `rgb(93, ${Math.floor(n/256)}, ${n%256})` &&
            el.checkVisibility({visibilityProperty:true,opacityProperty:true}))""", arg=last, timeout=4000)
    page.screenshot(path=str(args.output.with_suffix(".png")))
    key("q")
    expected = args.seconds * 1048576 + len(marker(0)) + len(b"\033[6n")
    for _ in range(150):
        lines = os.pread(log.fileno(), 4096, max(0, os.fstat(log.fileno()).st_size - 4096))
        if f"zeterm parsed bytes: {expected}\n".encode() in lines:
            break
        page.wait_for_timeout(40)
    else:
        raise RuntimeError("Parsed byte count mismatch")
    samples = page.evaluate("window.switches")
    marks = [n for n, _, _ in samples[1::2]]
    assert len(samples) == 100 and all(a < b for a, b in zip(marks, marks[1:]))
    times = [end - begin for _, begin, end in samples]
    result = dict(switches=len(times), seconds=float((home / "elapsed").read_text()),
                  parsed=expected, final_marker=last, cursor_ok=True,
                  p50_ms=percentile(times, .5), p95_ms=percentile(times, .95),
                  p99_ms=percentile(times, .99), max_ms=max(times))
    key("Control+Tab")
    page.wait_for_timeout(500)
    key("q")
    for _ in range(75):
        if (home / "secondary-ok").exists():
            break
        page.wait_for_timeout(40)
    else:
        raise RuntimeError("Second shell received unexpected input or size")
    print(result)
    data = dict(result=result, samples=samples, textures="datauri" if args.data_uri else "blob")
    if args.display_trace:
        data["display_timings"] = page.evaluate("window.displayTimings")
        if not data["display_timings"]:
            raise RuntimeError("No matching display batches")
    if args.fps:
        data["large_frames"] = page.evaluate("window.largeFrames")
    args.output.write_text(json.dumps(data) + "\n")


def measure(page, args, home, log):
    page.wait_for_function('Array.from(document.body.querySelectorAll("div")).some(el=>el.offsetWidth>780 && el.offsetHeight>400)', timeout=15000)
    page.wait_for_timeout(1200)
    page.evaluate(OBSERVE)
    if args.switch:
        return check_switch(page, args, home, log)
    if args.selection_style:
        return check_selection_style(page, args)
    if args.tabs or args.split:
        return check_tabs(page, args, home)
    if args.settings:
        return check_settings(page, args, home)
    if args.workspace:
        return check_workspace(page, args, home)
    if args.quick_open:
        from playwright.sync_api import TimeoutError as PlaywrightTimeout
        try:
            return check_quick_open(page, args)
        except PlaywrightTimeout:
            # Only this isolated synthetic fixture is safe to capture.
            print("Quick open timeout; last visible marker:", page.evaluate("window.seq"))
            page.screenshot(path=str(args.output.with_suffix(".timeout.png")),
                            clip=dict(x=0, y=0, width=1050, height=710))
            raise
    page.keyboard.press("Control+Shift+l")
    page.wait_for_timeout(1500)
    page.wait_for_function("window.seq === 0", timeout=10000)
    if args.specimen:
        return check_specimen(page, args, home)
    if args.lifecycle:
        return check_lifecycle(page, args, home)
    if args.guide:
        return check_guide(page, args)
    if args.large_paste:
        return check_large_paste(page, args)
    if args.find:
        return check_find(page, args)
    if args.drag:
        return check_drag(page, args, home)
    if args.paste:
        return check_paste(page, args, home)
    if args.zoom:
        return check_zoom(page, args, home)
    if args.palette:
        return report_palette(page, args, home)
    if args.widths:
        return report_widths(page, args, home)
    if args.compose:
        return compose(page, args)
    resize_for_replay(page)
    for i in range(1, args.keys + 1):
        page.keyboard.press("x")
        page.wait_for_function("n => window.seq === n", arg=i, timeout=3000)
    page.evaluate("window.streamStart = performance.now()")
    page.keyboard.press("s")
    page.wait_for_function("n => window.seq === n", arg=args.keys + args.seconds * 64,
                           timeout=(args.seconds + 30) * 1000)
    for _ in range(100):
        if (home / "cursor-ok").exists():
            break
        page.wait_for_timeout(20)
    else:
        raise RuntimeError("Final cursor report missing or incorrect")
    samples = page.evaluate("window.samples")
    keys = [elapsed for n, _, elapsed in samples if 0 < n <= args.keys]
    assert len(keys) == args.keys and None not in keys
    frames = [t for n, t, _ in samples if n > args.keys]
    intervals = [b - a for a, b in zip(frames, frames[1:])]
    stream_start = page.evaluate("window.streamStart")
    result = dict(stream_start_ms=stream_start, cursor_ok=True, keys=len(keys), key_p95_ms=percentile(keys, .95), key_p99_ms=percentile(keys, .99),
                  frames=len(frames), interval_p95_ms=percentile(intervals, .95) if intervals else None,
                  longest_gap_ms=round(max([frames[0] - stream_start, *intervals]), 3),
                  bytes=args.seconds * 1048576, seconds=float((home / "elapsed").read_text()))
    page.screenshot(path=str(args.output.with_suffix(".png")))
    page.keyboard.press("q")
    # Do not seek the child's shared log offset while GTK is still writing.
    expected = sum(len(marker(i)) for i in range(args.keys + 1)) + result["bytes"] + len(b"\033[6n")
    for _ in range(150):
        lines = os.pread(log.fileno(), 4096, max(0, os.fstat(log.fileno()).st_size - 4096))
        counts = [int(line.split(b": ")[1]) for line in lines.splitlines()
                  if line.startswith(b"zeterm parsed bytes: ")]
        if counts:
            break
        page.wait_for_timeout(20)
    result.update(expected_total_bytes=expected, parsed_total_bytes=counts[0] if counts else None)
    args.output.write_text(json.dumps(dict(result=result, samples=samples)))
    if counts != [expected]:
        raise RuntimeError(f"Expected {expected} parsed bytes, got {counts}")
    print(json.dumps(result))


def check_tour(page, args, home, returning):
    def capture(name, delay=550):
        page.wait_for_timeout(delay)
        page.screenshot(path=str(args.output.with_suffix("." + name + ".png")),
                        clip=dict(x=0, y=0, width=1060, height=710))
    click = page.mouse.click
    key = page.keyboard.press
    if returning:
        return check_returning_tour(page, home, capture)
    page.wait_for_function("""Array.from(document.body.querySelectorAll("div")).some(el => el.offsetWidth === 800 && el.offsetHeight >= 440)""", timeout=15000)
    capture("intro", 1100)
    click(765, 470)
    capture("vault")
    key("ArrowLeft")
    capture("back")
    key("ArrowRight")
    page.wait_for_timeout(400)
    click(765, 470)
    capture("search")
    click(765, 470)
    capture("workspace")

    click(799, 77)
    page.wait_for_timeout(600)
    key("Control+Shift+p")
    page.wait_for_timeout(500)
    page.keyboard.type("welcome", delay=60)
    page.wait_for_timeout(350)
    key("Enter")
    capture("replay", 900)
    click(765, 470)
    capture("dark")
    click(375, 391)
    capture("opened")
    storage = home / "default/storage.json"
    deadline = time.monotonic() + 6
    while not storage.exists() or json.loads(storage.read_text()).get("appearance") != "dark":
        if time.monotonic() > deadline:
            raise RuntimeError("Tour preferences did not reach disk")
        page.wait_for_timeout(100)
    assert json.loads(storage.read_text()).get("welcomeSeenV1") == "1"


def check_returning_tour(page, home, capture):
    key = page.keyboard.press
    capture("returning", 2300)
    page.mouse.move(1040,693)
    page.mouse.down()
    page.wait_for_timeout(150)
    page.mouse.move(336,581,steps=22)
    page.mouse.up()
    capture("large-workspace")
    key("Control+Shift+p")
    page.wait_for_timeout(600)
    page.keyboard.type("welcome", delay=60)
    page.wait_for_timeout(350)
    key("Enter")
    capture("large-intro", 900)
    key("ArrowRight")
    capture("large-vault")
    key("Escape")
    capture("dismiss")
    assert not (home / "tour-shell").exists()
    key("Control+Shift+p")
    page.wait_for_timeout(600)
    page.keyboard.type("welcome", delay=60)
    page.wait_for_timeout(350)
    key("Enter")
    page.wait_for_timeout(900)
    key("Control+Shift+l")
    capture("shell", 1500)
    assert (home / "tour-shell").exists(), "Tour shortcut did not open the PTY"
    key("x")
    deadline = time.monotonic() + 4
    while not (home / "tour-input").exists():
        if time.monotonic() > deadline:
            raise RuntimeError("Shell did not receive keyboard focus")
        page.wait_for_timeout(80)
    key("q")


def check_large_vault(page, args):
    page.wait_for_timeout(2600)
    page.mouse.click(770,95)
    page.wait_for_timeout(500)
    page.mouse.move(1040,693)
    page.mouse.down()
    page.wait_for_timeout(150)
    page.mouse.move(336,581,steps=22)
    page.wait_for_timeout(200)
    page.mouse.up()
    page.wait_for_function("""() => Array.from(document.querySelectorAll('div'))
        .some(el => el.offsetHeight === 568 && el.offsetWidth === 800)""", timeout=4000)
    page.keyboard.press("Control+Shift+o")
    def capture(name):
        page.wait_for_timeout(550)
        page.screenshot(path=str(args.output.with_suffix("." + name + ".png")),
                        clip=dict(x=0,y=0,width=840,height=605))
    capture("large")
    for _ in range(6):
        page.keyboard.press("Tab")
        page.wait_for_timeout(100)
    capture("large-focus")
    page.keyboard.press("Enter")
    capture("large-create")
    page.keyboard.press("Escape")
    capture("large-dismissed")
    print("GTK vault: 800 x 568, 200% font")


def check_hosts(page, args, home, log, capture, password, original):
    key = page.keyboard.press
    click = page.mouse.click
    def type_value(value):
        page.keyboard.type(value, delay=25)
        page.wait_for_timeout(90)
    def next_field(value):
        key("Tab")
        page.wait_for_timeout(150)
        type_value(value)
    def committed(previous, name):
        deadline = time.monotonic() + 12
        while original.read_bytes() == previous:
            if time.monotonic() > deadline:
                capture("failed-" + name)
                raise RuntimeError("Revision not saved")
            page.wait_for_timeout(90)
        capture(name, 2400)
        data = original.read_bytes()
        assert data.startswith(b"age-encryption.org/v1\n")
        return data

    initial = original.read_bytes()
    click(511,417)
    capture("empty")
    key("Tab")
    page.wait_for_timeout(160)
    key("Enter")
    capture("add")
    type_value("North")
    key("Tab")
    page.wait_for_timeout(160)
    key("Space")
    capture("favorite")
    next_field("node.invalid")
    next_field("65536")
    capture("invalid-port")
    click(510, 620)
    capture("first-error")
    assert original.read_bytes() == initial
    key("Control+a")
    type_value("2222")
    capture("corrected-port")
    next_field("qa, blue")
    next_field(password)
    capture("draft")
    key("Tab")
    page.wait_for_timeout(200)
    key("Enter")
    first = committed(initial, "saved")
    type_value("unmatched")
    capture("no-match")
    key("Control+a")
    key("#")
    type_value("BLUE")
    capture("tag")
    click(430,309)
    capture("edit")
    key("Control+a")
    type_value("South")
    for _ in range(5):
        key("Tab")
        page.wait_for_timeout(150)
    type_value(password)
    key("Tab")
    page.wait_for_timeout(160)
    key("Enter")
    second = committed(first, "updated")
    key("Escape")
    page.wait_for_timeout(450)
    click(797,76)
    page.wait_for_timeout(500)
    key("Control+Shift+o")
    page.wait_for_timeout(500)
    click(521,252)
    capture("locked")
    click(462,308)
    type_value(password)
    click(485,355)
    page.wait_for_timeout(2500)
    click(511,417)
    capture("reopened")
    click(430,309)
    capture("persisted")
    key("Control+a")
    type_value("Unsaved")
    for _ in range(5):
        key("Tab")
        page.wait_for_timeout(150)
    type_value("incorrect-test-passphrase")
    key("Tab")
    page.wait_for_timeout(150)
    key("Enter")
    capture("rejected", 3000)
    assert original.read_bytes() == second
    for _ in range(8):
        key("Tab")
        page.wait_for_timeout(120)
    key("Enter")
    capture("confirm")
    click(460,290)
    type_value(password)
    key("Tab")
    page.wait_for_timeout(150)
    key("Enter")
    final = committed(second, "removed")
    def quick(command):
        key("Control+Shift+p")
        page.wait_for_timeout(550)
        type_value(command)
        page.wait_for_timeout(350)
        key("Enter")
        page.wait_for_timeout(600)

    key("Escape")
    page.wait_for_timeout(450)
    quick("add host")
    capture("quick-add")
    key("Escape")
    page.wait_for_timeout(500)
    key("Control+Shift+o")
    page.wait_for_timeout(550)
    click(521,252)
    page.wait_for_timeout(500)
    key("Escape")
    page.wait_for_timeout(500)
    quick("manage hosts")
    capture("quick-locked")
    click(462,308)
    type_value(password)
    click(485,355)
    capture("quick-unlocked", 2800)
    assert original.read_bytes() == final
    markers = [password.encode(), b"samplecredential9", b"node.invalid", b"incorrect-test-passphrase"]
    for data in [initial, first, second, final, os.pread(log.fileno(),os.fstat(log.fileno()).st_size,0)]:
        assert not any(marker in data for marker in markers)
    args.output.write_text(json.dumps({"changes": 3, "plaintext_marker": False}) + "\n")


def check_directory(page, args, home, log, capture, password):
    key = page.keyboard.press
    def click(x,y):
        page.mouse.click(x,y)
        page.wait_for_timeout(350)
    def enter(value):
        page.keyboard.type(value,delay=30)
        page.wait_for_timeout(200)
    def quick(query):
        key("Escape")
        page.wait_for_timeout(450)
        key("Control+Shift+p")
        page.wait_for_timeout(600)
        enter(query)
        page.wait_for_timeout(300)
        key("Enter")
        page.wait_for_timeout(600)

    def committed(previous, name):
        deadline = time.monotonic()+12
        while path.read_bytes() == previous:
            if time.monotonic()>deadline:
                capture("failed-"+name)
                raise RuntimeError("Directory change was not saved")
            page.wait_for_timeout(100)
        capture(name,2400)
        data = path.read_bytes()
        assert data.startswith(b"age-encryption.org/v1\n")
        return data

    fixture = args.directory.resolve()
    path = home / "dev.zeterm.desktop" / "vault.age"
    path.parent.mkdir(exist_ok=True)
    subprocess.run([fixture, path],check=True)
    initial = path.read_bytes()
    click(460,263)
    enter(password)
    click(485,315)
    # Wait for the unlocked vault's inactivity hint, outside the busy overlay.
    for _ in range(180):
        png = page.screenshot()
        if len(painted_colors(page, png, [320, 163, 80, 48])) > 15:
            break
        page.wait_for_timeout(350)
    else:
        raise RuntimeError("No unlocked directory appeared")
    capture("overview")
    click(352,428)
    capture("groups")
    click(714,256)
    capture("edit",900)
    click(501,262)
    capture("parents")
    click(443,391)
    capture("cycle")
    assert path.read_bytes() == initial
    click(501,262)
    click(445,425)
    capture("preview")
    page.mouse.move(534,525)
    page.mouse.wheel(0,650)
    capture("scrolled",800)
    click(470,577)
    enter(password)
    key("Tab")
    page.wait_for_timeout(250)
    key("Enter")
    moved = committed(initial,"moved")
    quick("manage identities")
    capture("identities")
    click(501,171)
    capture("new")
    enter("Operator")
    key("Tab")
    page.wait_for_timeout(180)
    enter("ops")
    click(472,345)
    capture("auth")
    click(449,420)
    capture("password")
    click(464,402)
    enter("synthetic-login-42")
    capture("filled")
    key("Tab")
    page.wait_for_timeout(200)
    enter(password)
    key("Tab")
    page.wait_for_timeout(200)
    capture("submit-identity")
    key("Enter")
    final = committed(moved,"linked")
    click(450,351)
    capture("references",850)
    key("Escape")
    page.wait_for_timeout(500)
    click(797,76)
    key("Control+Shift+o")
    page.wait_for_timeout(600)
    click(521,252)
    capture("locked")
    quick("manage hosts")
    click(462,308)
    enter(password)
    click(485,355)
    capture("reopened",2600)
    click(430,309)
    capture("host",850)
    page.mouse.move(551,518)
    page.mouse.wheel(0,470)
    capture("effective",900)
    assert path.read_bytes() == final
    subprocess.run([fixture,path,"--verify"],check=True)
    click(504,473)
    capture("host-choice")
    key("ArrowDown")
    page.wait_for_timeout(250)
    key("Enter")
    capture("override")
    key("Tab")
    page.wait_for_timeout(300)
    enter(password)
    key("Tab")
    page.wait_for_timeout(250)
    key("Enter")
    overridden = committed(final,"overridden")
    quick("manage identities")
    capture("dark-identities")
    click(460,238)
    capture("credential",900)
    assert path.read_bytes() == overridden
    subprocess.run([fixture,path,"--verify","--override"],check=True)
    markers = [password.encode(),b"synthetic-login-42",b"samplecredential9",b"synthetic private note",b"build.invalid"]
    for data in [initial,moved,final,overridden,os.pread(log.fileno(),os.fstat(log.fileno()).st_size,0)]:
        assert not any(marker in data for marker in markers)
    args.output.write_text(json.dumps({"changes":3,"reopened":True,"plaintext_marker":False})+"\n")


def wait_for_vault(page, capture, large=False):
    # A locked dialog and the in-progress notice can both have 440px
    # layout nodes. Wait for the actual vault surface at the Hosts row.
    page.wait_for_timeout(500)
    palette = json.loads((Path(__file__).resolve().parents[1] / "theme.json").read_text())["cssVars"]
    role = "primary" if large else "popover"
    surfaces = [str(int(palette[mode][role][1:], 16)) for mode in ("light", "dark")]
    deadline = time.monotonic() + 90
    while True:
        patch = page.screenshot(clip=dict(x=90 if large else 300, y=338 if large else 405, width=20, height=8))
        colors = painted_colors(page, patch, [12, 0, 8, 8])
        outside = painted_colors(page, patch, [0, 0, 4, 8])
        if any(colors.get(c, 0) >= 60 and not outside.get(c) for c in surfaces):
            break
        if time.monotonic() > deadline:
            capture("unlock-failed")
            raise RuntimeError("Vault did not open")
        page.wait_for_timeout(400)


def check_agent(page, args, home, capture, key, click, expect_file, archive, original, known):
    """Exercise a fresh OpenSSH agent. No access to the caller's agent or keys."""
    env = dict(PATH="/usr/bin:/bin", HOME=str(home), SSH_AUTH_SOCK=str(home / "agent.sock"))
    private = home / "agent"
    agent = subprocess.Popen(["ssh-agent", "-D", "-a", env["SSH_AUTH_SOCK"]],
                             env=env, stdout=subprocess.DEVNULL)
    try:
        expect_file("agent.sock")
        assert not (home / "signed").exists()
        click(514, 594, 1000)
        expect_file("finished")
        capture("empty-agent")
        assert known.is_file() and not (home / "opened").exists()
        assert not (home / "auth-count").exists()
        pin = known.read_bytes()
        (home / "finished").unlink()
        subprocess.run(["ssh-add", "-q", private], env=env, check=True)
        private.unlink()
        page.mouse.move(501, 329)
        capture("agent-hover")
        page.mouse.down()
        capture("agent-pressed", 160)
        page.mouse.up()
        expect_file("opened")
        signature = expect_file("signed").read_text()
        if args.agent == "rsa":
            assert signature in ("rsa-sha2-256", "rsa-sha2-512"), signature
        else:
            assert signature == "ssh-ed25519", signature
        capture("agent-shell", 700)
        key("x")
        expect_file("received")
        key("q")
        expect_file("finished")
        capture("agent-exit", 800)
        assert archive.read_bytes() == original and known.read_bytes() == pin
        assert not (home / "auth-count").exists()
        args.output.write_text(json.dumps(dict(signature=signature, empty_agent_rejected=True,
                                               password_attempts=0, shell_input=True,
                                               unchanged_vault=True, unchanged_pin=True)) + "\n")
    finally:
        agent.terminate()
        agent.wait(timeout=5)


def check_ssh(page, args, home, log, capture, password):
    if args.agent:
        subprocess.run(["ssh-keygen", "-q", "-t", args.agent, "-N", "", "-C", "synthetic",
                        "-f", home / "agent"], check=True)
    server, generator = [path.resolve() for path in args.ssh]
    peer = None
    service = subprocess.Popen([server, home], cwd=home)
    try:
        def expect_file(name):
            path = home / name
            deadline = time.monotonic() + 6
            while not path.exists():
                if service.poll() is not None or time.monotonic() > deadline:
                    capture("missing-" + name.replace("/", "-"))
                    raise RuntimeError("Missing SSH checkpoint: " + name)
                page.wait_for_timeout(50)
            return path

        def expect_auth(number):
            path = expect_file("auth-count")
            deadline = time.monotonic() + 6
            while int(path.read_text()) < number and time.monotonic() < deadline:
                page.wait_for_timeout(40)
            assert int(path.read_text()) == number

        port = expect_file("port").read_text()
        data = home / "dev.zeterm.desktop"
        data.mkdir(exist_ok=True)
        archive = data / "vault.age"
        known = data / "known_hosts"
        if args.quick_connect:
            # Start with no archive, keychain entry or existing host record.
            agent = None
            try:
                if args.agent:
                    env = dict(PATH="/usr/bin:/bin", HOME=str(home), SSH_AUTH_SOCK=str(home / "agent.sock"))
                    agent = subprocess.Popen(["ssh-agent", "-D", "-a", env["SSH_AUTH_SOCK"]],
                                             env=env, stdout=subprocess.DEVNULL)
                    expect_file("agent.sock")
                    subprocess.run(["ssh-add", "-q", home / "agent"], env=env, check=True)
                    (home / "agent").unlink()
                user = "read" if args.agent else "write"
                key = page.keyboard.press
                page.keyboard.type(f"{user}@127.0.0.1:{port}")
                capture("address")
                key("Enter")
                capture("review")
                def capture_pending(submit, phase):
                    # Hold only the isolated loopback fixture, never the UI.
                    service.send_signal(signal.SIGSTOP)
                    try:
                        submit()
                        capture(phase, 350)
                        if phase == "busy":
                            capture("turn", 230)
                    finally:
                        service.send_signal(signal.SIGCONT)

                if args.agent:
                    capture_pending(lambda: page.mouse.click(300, 333), "busy")
                else:
                    page.mouse.click(295, 281)
                    capture("method", 800)
                    page.mouse.click(249, 366)
                    capture("password", 850)
                    page.mouse.click(250, 356)
                    page.keyboard.type("samplecredential9")
                    capture_pending(lambda: key("Enter"), "busy")
                capture("verify", 1200)
                assert not (home / "auth-count").exists() and not (home / "signed").exists()
                capture_pending(lambda: page.mouse.click(387, 487), "auth")
                expect_file("opened")
                capture("connected", 850)
                key("x")
                expect_file("received")
                key("q")
                expect_file("finished")
                if args.agent:
                    expect_file("signed")
                    assert not (home / "auth-count").exists()
                else:
                    expect_auth(1)
                assert not archive.exists() and not known.exists()
                storage = (home / "default/storage.json").read_bytes()
                assert b"127.0.0.1" not in storage and b"samplecredential9" not in storage
                args.output.write_text(json.dumps(dict(method=args.agent or "password",
                    shell_input=True, vault_created=False, trust_once=True)) + "\n")
                return
            finally:
                if agent is not None:
                    agent.terminate()
                    agent.wait(timeout=5)

        ports = [port]
        if args.multi_remote:
            root = home / "peer"
            root.mkdir()
            peer = subprocess.Popen([server, root], cwd=root)
            ports.append(expect_file("peer/port").read_text())
        subprocess.run([generator, archive, "--agent" if args.agent else "--ssh", *ports], check=True)
        original = archive.read_bytes()
        key = page.keyboard.press

        def click(x, y, wait=450):
            page.mouse.click(x, y)
            page.wait_for_timeout(wait)

        def hosts():
            key("Control+Shift+o")
            page.wait_for_timeout(650)
            click(511, 417)

        def review():
            click(695, 309)

        def start():
            click(512, 294)

        def wait_for_fingerprint(large=False):
            # Wait for the fingerprint card, not an assumed handshake duration.
            palette = json.loads((Path(__file__).resolve().parents[1] / "theme.json").read_text())["cssVars"]
            mode = "dark" if args.dark else "light"
            color = str(int(palette[mode]["background"][1:], 16))
            deadline = time.monotonic() + 15
            while True:
                patch = page.screenshot(clip=dict(x=930 if large else 707, y=555 if large else 380,
                                                  width=8, height=8))
                if painted_colors(page, patch, [0, 0, 8, 8]).get(color, 0) >= 60:
                    return
                if time.monotonic() >= deadline:
                    capture("missing-fingerprint")
                    raise RuntimeError("Host fingerprint card did not appear")
                page.wait_for_timeout(200)

        if args.large_sftp:
            (home / "Documents").mkdir()
            (home / "Documents" / "备忘.txt").write_text("sample")
            click(410, 435)
            page.keyboard.type(password, delay=30)
            click(480, 497)
            wait_for_vault(page, capture, large=True)
            click(492, 586, 1000)
            capture("large-hosts")
            click(890, 426, 1000)
            capture("large-review")
            click(512, 409, 600)
            wait_for_fingerprint(large=True)
            for _ in range(10):
                page.mouse.wheel(0, 800)
            capture("verify")
            click(525, 570, 1300)
            expect_file("opened")
            key("Control+Shift+f")
            expect_file("listed-work")
            capture("files", 900)
            page.mouse.move(1040, 693)
            page.mouse.down()
            page.wait_for_timeout(150)
            page.mouse.move(448, 693, steps=18)
            page.wait_for_timeout(200)
            page.mouse.up()
            page.wait_for_function("""() => Array.from(document.querySelectorAll('div'))
                .some(el => el.offsetWidth === 800)""", timeout=4000)
            capture("minimum")
            click(728, 556)
            page.keyboard.type("../a", delay=40)
            key("Enter")
            capture("invalid")
            click(574, 458)
            capture("cancel")
            click(134, 476, 1100)
            capture("documents")
            click(346, 564, 800)
            page.keyboard.type("local.txt", delay=45)
            key("Enter")
            assert expect_file("Documents/local.txt").read_bytes() == b""
            capture("created")
            click(125, 302)
            click(238, 560)
            capture("properties")
            page.mouse.move(195, 422)
            for _ in range(8):
                page.mouse.wheel(0, 600)
            capture("properties-more")
            click(334, 568)
            capture("large-review-copy")
            page.mouse.move(180, 389)
            for _ in range(6):
                page.mouse.wheel(0, 450)
            capture("large-review-more")
            click(181, 499)
            capture("large-return")
            click(216, 567)
            capture("return-to-list")
            click(634, 482)
            expect_file("listed-reports")
            capture("large-reports", 900)
            if args.batch:
                click(201, 168)
                click(214, 564)
                capture("large-selection", 850)
                click(332, 564)
                capture("large-batch-review", 1050)
                assert not (home / "remote-upload").exists()
                click(221, 505)
                capture("large-batch-back", 900)
                click(62, 568, 850)
                capture("large-batch-exit")
            click(590, 308)
            click(642, 565)
            capture("large-download-details")
            click(700, 564)
            capture("large-download-review")
            click(447, 494)
            key("Control+a")
            page.keyboard.type("discard.txt", delay=45)
            capture("large-save-as")
            click(586, 505)
            capture("large-discard-name")
            assert not (home / "Documents/discard.txt").exists()
            click(694, 495)
            expect_file("closed-download")
            assert expect_file("Documents/周报.txt").read_bytes() == bytes(range(256)) * 8
            capture("large-download-complete", 800)
            if args.queue:
                (home / "closed-download").unlink()
                click(704, 469)
                capture("large-next")
                click(448, 400)
                key("Control+a")
                page.keyboard.type("extra.txt", delay=45)
                key("Enter")
                capture("large-next-review")
                click(697, 403)
                expect_file("closed-download")
                capture("large-queued", 900)
                assert (home / "Documents/extra.txt").read_bytes() == bytes(range(256)) * 8
                click(309, 564)
                capture("large-activity", 850)
            key("Escape")
            capture("back")
            key("x")
            expect_file("received")
            key("q")
            expect_file("finished")
            expect_auth(1)
            assert archive.read_bytes() == original and not known.exists()
            args.output.write_text(json.dumps(dict(authentications=1, shell_input=True, width=800,
                                                   font_scale=2, local_file=True, downloaded=2048,
                                                   extra_download=2048 if args.queue else 0)) + "\n")
            return

        if args.space_files:
            def download(name=None):
                click(656, 404)
                click(830, 516)
                click(898, 516)
                if name:
                    click(559, 468)
                    key("Control+a")
                    page.keyboard.type(name, delay=35)
                    key("Enter")
                    capture("save-as")
                click(868, 468)
                return expect_file(name or "notes.txt")

            def concurrent_downloads():
                nonlocal service
                first = download()
                click(882, 90, 900)
                click(226, 370, 950)
                expect_file("peer/listed-work")
                second = download("deploy.txt")
                click(882, 90, 950)
                sizes = (first.stat().st_size, second.stat().st_size)
                capture("concurrent", 1700)
                payload = bytes(range(256)) * 16384
                assert 0 < sizes[0] < first.stat().st_size < len(payload)
                assert 0 < sizes[1] < second.stat().st_size < len(payload)
                service.terminate()
                service.wait(timeout=5)
                capture("offline", 2000)
                partial = first.read_bytes()
                assert 0 < len(partial) < len(payload) and payload.startswith(partial)
                # Reconnect only on explicit review, leaving the interrupted file alone.
                (home / "port").unlink()
                (home / "opened").unlink()
                (home / "listed-work").unlink()
                service = subprocess.Popen([server, home, port], cwd=home)
                assert expect_file("port").read_text() == port
                click(224, 204, 900)
                capture("reconnect-review")
                expect_auth(1)
                click(705, 314)
                capture("reconnect-verify", 1100)
                click(694, 539)
                expect_file("opened")
                capture("reconnected", 1000)
                key("x")
                expect_file("received")
                assert not (home / "peer/received").exists()
                expect_auth(2)
                deadline = time.monotonic() + 50
                while not (home / "peer/closed-slow").exists():
                    if time.monotonic() >= deadline:
                        raise RuntimeError("The unaffected session did not finish")
                    page.wait_for_timeout(200)
                assert second.read_bytes() == bytes(reversed(range(256))) * 16384
                assert first.read_bytes() == partial
                assert expect_file("peer/auth-count").read_text().strip() == "1"
                assert archive.read_bytes() == original and not known.exists()
                key("Control+Shift+h")
                page.wait_for_timeout(800)
                click(62, 224)
                capture("recovered", 950)
                click(210, 520)
                expect_file("listed-work")
                capture("reopened-files")
                assert first.read_bytes() == partial
                expect_auth(2)
                args.output.write_text(json.dumps(dict(authentications=[2, 1],
                    interrupted_bytes=len(partial), preserved=True, peer_bytes=len(payload),
                    received_on_reconnected_pane=True, relisted=True)) + "\n")

            # Isolated fixture only. A real host list replaces the short busy notice.
            click(617, 328)
            page.keyboard.type(password, delay=30)
            click(684, 377)
            deadline = time.monotonic() + 90
            while time.monotonic() < deadline:
                png = page.screenshot()
                # Read only the first Connect caption, not the busy card's shadow.
                if len(painted_colors(page, png, [906, 316, 66, 28])) > 12:
                    break
                page.wait_for_timeout(350)
            else:
                raise RuntimeError("No host action appeared after unlocking")
            capture("hosts", 800)
            if args.batch_hosts:
                # Fixed Broadway window. Keep the action targets together as the toolbar evolves.
                select_all, favorites, tags, move = 770, 838, 894, 946

                def toolbar(x):
                    click(x, 274)

                toolbar(651)
                capture("empty", 850)
                click(565, 331)
                click(565, 391)
                capture("selection")
                toolbar(favorites)
                capture("favorites")
                click(904, 205)
                toolbar(move)
                click(623, 271)
                capture("destinations")
                click(571, 351)
                capture("move")
                click(904, 205)
                capture("returned")
                click(552, 226)
                page.keyboard.type("Build")
                capture("filtered")
                toolbar(select_all)
                capture("one")
                click(552, 226)
                key("Control+a")
                key("Backspace")
                page.wait_for_timeout(350)
                toolbar(select_all)
                toolbar(tags)
                capture("tag-input")
                click(561, 330)
                page.keyboard.type("prod", delay=50)
                capture("tags")
                assert archive.read_bytes() == original
                click(558, 525)
                page.keyboard.type(password, delay=30)
                key("Tab")
                page.wait_for_timeout(250)
                key("Enter")
                deadline = time.monotonic() + 90
                while archive.read_bytes() == original:
                    if time.monotonic() > deadline:
                        capture("batch-failed")
                        raise RuntimeError("No batch revision")
                    page.wait_for_timeout(350)
                subprocess.run([generator, archive, "--verify-batch"], check=True)
                capture("saved", 1200)
                assert not (home / "auth-count").exists()
                assert not (home / "peer/auth-count").exists()
                args.output.write_text(json.dumps(dict(reopened=True, hosts=2, tag="prod",
                    notes_preserved=True, ssh_started=False)) + "\n")
                return
            if args.inspect_groups:
                click(184, 323)
                capture("tree")
                click(477, 328)
                capture("closed")
                click(477, 328)
                capture("expanded")
                click(585, 329)
                capture("branch")
                click(475, 215)
                capture("tree-back")
                click(591, 268)
                capture("empty")
                click(887, 205)
                capture("add-here")
                click(184, 323)
                click(935, 328)
                capture("subgroup")
                click(184, 323)
                click(980, 382)
                capture("edit-group")
                click(184, 323)
                click(585, 382)
                capture("leaf")
                click(943, 216)
                capture("cleared")
                assert archive.read_bytes() == original and not known.exists()
                assert not (home / "auth-count").exists()
                assert not (home / "peer/auth-count").exists()
            if args.inspect_hosts:
                # Both rows are under West / Lab. Sort with Build open, then
                # check that Copy and Duplicate still target Build, not index 0.
                click(540, 227)
                page.keyboard.type("@West")
                capture("group", 850)
                click(613, 332, 850)
                capture("details")
                click(582, 274)
                capture("sorted")
                click(940, 490)
                capture("copied")
                click(895, 450)
                capture("duplicate")
                click(180, 202)
                capture("restored")
                click(610, 332)
                capture("override")
                click(828, 450)
                capture("edit")
                click(199, 261)
                capture("new")
                click(180, 202)
                click(540, 227)
                key("Control+a")
                key("Control+v")
                capture("paste")
                assert archive.read_bytes() == original and not known.exists()
                assert not (home / "auth-count").exists()
                assert not (home / "peer/auth-count").exists()
                # Start the ordinary two-session check with a fresh search.
                key("Control+a")
                key("Backspace")
                click(582, 274)
                capture("ready")
            click(938, 331)
            capture("review")
            click(705, 314)
            capture("verify", 1100)
            click(694, 539)
            expect_file("opened")
            capture("remote", 900)
            key("Control+Shift+h")
            capture("recent", 850)
            if args.multi_remote:
                # Deploy is the second favorite on Home.
                click(256, 433, 850)
                capture("second-review")
                click(705, 314)
                capture("second-verify", 1050)
                click(694, 539)
                expect_file("peer/opened")
                page.wait_for_timeout(750)
                key("Control+Shift+h")
                capture("both", 850)
                click(62, 224)
                capture("sessions")
                click(220, 204)
                expect_file("listed-work")
                assert not (home / "peer/sftp").exists()
                capture("first-files")
                if args.concurrent_downloads:
                    return concurrent_downloads()
                click(882, 90)
                capture("switch")
                click(220, 258)
                expect_file("peer/listed-work")
                capture("second-files")
                key("Escape")
                page.wait_for_timeout(750)
                key("x")
                expect_file("peer/received")
                assert not (home / "received").exists()
                key("Control+Shift+h")
                page.wait_for_timeout(750)
                click(62, 224)
                click(220, 204)
                capture("again")
                key("Escape")
                page.wait_for_timeout(750)
                key("x")
                expect_file("received")
                assert not (home / "peer/finished").exists()
                expect_auth(1)
                assert expect_file("peer/auth-count").read_text().strip() == "1"
                assert archive.read_bytes() == original and not known.exists()
                args.output.write_text(json.dumps(dict(authentications=[1, 1], listed=[True, True],
                                                       input_order=["Deploy", "Build"])) + "\n")
                return
            click(62, 224)
            capture("hub", 850)
            click(220, 204)
            expect_file("sftp")
            expect_file("listed-work")
            capture("files", 850)
            key("Escape")
            page.wait_for_timeout(700)
            key("x")
            expect_file("received")
            key("q")
            expect_file("finished")
            expect_auth(1)
            assert archive.read_bytes() == original and not known.exists()
            args.output.write_text(json.dumps(dict(authentications=1, listed=True, returned=True)) + "\n")
            return

        click(462, 308)
        page.keyboard.type(password, delay=30)
        click(485, 355)
        wait_for_vault(page, capture)
        click(511, 417)
        capture("list")
        review()
        capture("review")
        start()
        if args.sftp:
            wait_for_fingerprint()
        capture("verify", 900)
        if args.sftp:
            (home / "Documents").mkdir()
            (home / "Documents" / "备忘.txt").write_text("sample")
            click(514, 550, 1100)
            expect_file("opened")
            capture("shell")
            key("Control+Shift+f")
            capture("files", 1100)
            expect_file("sftp")
            def listed(name):
                expect_file("listed-" + name).unlink()

            listed("work")
            if args.batch:
                docs = home / "Documents"
                if args.batch_upload:
                    (docs / "rival.txt").write_bytes(b"local writer")
                    click(185, 390)
                    click(660, 390)
                    listed("reports")
                    capture("upload-sources", 800)
                    click(313, 187)
                    click(354, 560)
                    capture("upload-all")
                    click(444, 560)
                    capture("upload-many")
                    click(912, 228)
                    capture("batch-withdrawn-review")
                    click(930, 228)
                    assert not (home / "rival").exists()
                    assert not (home / "remote-upload").exists()
                    click(444, 560)
                    capture("upload-reconfirmed")
                    click(439, 513)
                    expect_file("observed-rival")
                    expect_file("verified-close")
                    capture("batch-uploaded", 900)
                    click(267, 610)
                    capture("upload-results", 850)
                    key("Escape")
                    page.wait_for_timeout(550)
                    click(973, 128)
                    capture("background-error", 1200)
                    assert (home / "rival").read_bytes() == b"other writer"
                    assert (home / "remote-upload").read_bytes() == b"sample"
                    assert (docs / "rival.txt").read_bytes() == b"local writer"
                    expect_auth(1)
                    args.output.write_text(json.dumps(dict(authentications=1,
                        conflict_preserved=True, uploaded=6)) + "\n")
                    return
                (home / "batch").touch()
                for i in range(7):
                    (docs / f"item{i}.txt").write_bytes(b"local")
                (docs / "c-existing.txt").write_bytes(b"original")
                click(185, 390)
                click(660, 390)
                listed("reports")
                capture("batch-sources", 850)
                click(313, 187)
                click(354, 560)
                capture("capacity")
                click(444, 560)
                capture("capacity-blocked")
                click(151, 610)
                capture("visibility-reset")
                click(151, 610)
                click(117, 560)
                click(350, 186)
                page.keyboard.type("ITEM", delay=65)
                capture("filter-source")
                click(313, 187)
                click(354, 560)
                capture("filter-all")
                click(117, 560)
                capture("filter-return")
                click(350, 186)
                click(750, 187)
                click(604, 305)
                capture("picked")
                # Traverse the synthetic nine-file list and both toolbars.
                # Pointer selection alone does not grant keyboard focus.
                for _ in range(29):
                    key("Tab")
                    page.wait_for_timeout(90)
                capture("keyboard-focus")
                key("Space")
                capture("keyboard-toggle")
                click(791, 560)
                capture("picked-all")
                click(872, 560)
                capture("batch-review")
                assert not (docs / "a-slow.txt").exists()
                click(880, 513)
                partial = expect_file("Documents/a-slow.txt")
                capture("batch-running")
                click(845, 610)
                capture("batch-paused", 850)
                frozen = partial.stat().st_size
                click(268, 610)
                capture("batch-queue", 850)
                click(652, 421)
                capture("batch-withdrawn")
                click(649, 325)
                expect_file("closed-slow")
                expect_file("closed-download")
                capture("batch-results", 1000)
                click(649, 510)
                capture("conflict-dismissed", 700)
                assert 0 < frozen == partial.stat().st_size < 4194304
                assert not (home / "opened-skip").exists()
                assert not (docs / "b-skip.txt").exists()
                assert (docs / "c-existing.txt").read_bytes() == b"original"
                assert (docs / "周报.txt").read_bytes() == bytes(range(256)) * 8
                expect_auth(1)
                args.output.write_text(json.dumps(dict(authentications=1, cancelled=frozen,
                    skipped=True, conflict_preserved=True, downloaded=2048)) + "\n")
                return
            if args.queue:
                click(185, 390)
                click(658, 451)
                click(821, 559)
                click(900, 559)
                click(868, 512)
                partial = expect_file("Documents/notes.txt")
                click(846, 610, 1100)
                capture("paused")
                frozen = partial.stat().st_size
                click(821, 559)
                click(660, 390)
                listed("reports")
                click(650, 280)
                click(821, 559)
                if args.verify_failure:
                    (home / args.verify_failure).touch()
                    click(170, 280)
                    click(389, 559)
                    click(460, 559)
                    capture("queue-upload")
                    click(436, 512)
                names = ("skip.txt", "keep.txt")
                if args.disconnect_transfer:
                    names += tuple(f"copy{i}.txt" for i in range(5))
                for name in names:
                    click(898, 560)
                    click(559, 512)
                    key("Control+a")
                    page.keyboard.type(name, delay=40)
                    key("Enter")
                    capture("review-" + name)
                    click(868, 512)
                capture("queued")
                assert partial.stat().st_size == frozen
                assert not (home / "closed-download").exists()
                assert all(not (home / "Documents" / n).exists() for n in names)
                assert 0 < frozen < 4 * 1024 * 1024
                assert partial.read_bytes() == (bytes(range(256)) * 16384)[:frozen]
                click(266, 610)
                capture("queue", 900)
                if args.disconnect_transfer:
                    expect_auth(1)
                    service.terminate()
                    service.wait(timeout=5)
                    capture("offline-queue", 1600)
                    key("Escape")
                    page.wait_for_timeout(650)
                    key("Control+Shift+i")
                    capture("offline-retained", 900)
                    assert partial.stat().st_size == frozen
                    assert all(not (home / "Documents" / n).exists() for n in names)
                    args.output.write_text(json.dumps(dict(authentications=1,
                        disconnected_bytes=frozen, unwritten=len(names))) + "\n")
                    return
                page.mouse.move(453, 368)
                capture("queue-target", 900)
                if args.verify_failure:
                    assert not (home / "remote-upload").exists()
                    click(650, 326)
                    expect_file("closed-slow")
                    expect_file("closed-upload")
                    expect_file("verifying" if args.verify_failure == "mismatch" else "denied-verify")
                    assert not (home / "Documents/keep.txt").exists()
                    expect_file("Documents/keep.txt")
                    capture("mixed-results", 1100)
                    for name in names:
                        assert (home / "Documents" / name).read_bytes() == bytes(range(256)) * 8
                    assert (home / "remote-upload").read_bytes() == b"sample"
                    expect_auth(1)
                    args.output.write_text(json.dumps(dict(authentications=1,
                        fault=args.verify_failure, uploaded=6, subsequent_downloads=2)) + "\n")
                    return
                click(650, 420)
                capture("withdrawn")
                click(650, 326)
                expect_file("closed-slow")
                expect_file("closed-download")
                capture("results", 900)
                assert not (home / "Documents/skip.txt").exists()
                assert (home / "Documents/keep.txt").read_bytes() == bytes(range(256)) * 8
                assert partial.stat().st_size == frozen
                key("Escape")
                key("x")
                expect_file("received")
                key("Control+Shift+i")
                capture("retained", 800)
                click(650, 413)
                capture("dismissed", 650)
                click(566, 410)
                capture("task-folders", 950)
                listed("reports")
                expect_auth(1)
                args.output.write_text(json.dumps(dict(authentications=1, shell_input=True,
                    cancelled_bytes=frozen, withdrawn_unwritten=True, verified_bytes=2048)) + "\n")
                return
            if args.transfer:
                source = (home / "Documents/备忘.txt").rename(home / "Documents/备忘.txt.bak")
                payload = bytes(range(256)) * 4096 + b"end"
                source.write_bytes(payload)
                click(185, 390)
                click(660, 390)
                listed("reports")
                capture("sources", 800)
                click(650, 280)
                click(821, 559)
                capture("download-details")
                click(898, 560)
                # Editing the other column invalidates the pending confirmation.
                click(489, 228)
                key("Control+a")
                page.keyboard.type("/other", delay=40)
                capture("review-withdrawn")
                click(494, 228)
                click(898, 560)
                capture("download-review")
                assert not (home / "Documents" / "周报.txt").exists()
                page.mouse.move(868, 512)
                capture("hover-copy", 300)
                page.mouse.down()
                capture("pressed-copy", 250)
                page.mouse.up()
                expect_file("closed-download").unlink()
                capture("downloaded", 1050)
                saved = home / "Documents" / "周报.txt"
                assert expect_file("Documents/周报.txt").read_bytes() == bytes(range(256)) * 8
                # The second download must not even overwrite an equal-length edit.
                edited = bytes(reversed(range(256))) * 8
                saved.write_bytes(edited)
                click(910, 607)
                click(903, 560)
                click(868, 512)
                expect_file("closed-download").unlink()
                capture("conflict", 800)
                assert saved.read_bytes() == edited
                click(910, 607)
                click(790, 559)
                click(165, 337)
                click(389, 559)
                capture("upload-details")
                click(460, 559)
                capture("upload-review")
                page.mouse.move(122, 512)
                capture("rename-hover", 650)
                page.mouse.down()
                capture("rename-pressed", 200)
                page.mouse.up()
                capture("save-as")
                key("Control+a")
                page.keyboard.type("../rival.txt", delay=45)
                key("Enter")
                capture("invalid-copy-name")
                assert not (home / "rival").exists()
                key("Control+a")
                page.keyboard.type("rival.txt", delay=45)
                key("Enter")
                capture("rival-review")
                assert not (home / "rival").exists()
                click(436, 512)
                expect_file("observed-rival")
                capture("upload-conflict")
                assert (home / "rival").read_bytes() == b"other writer"
                click(911, 609)
                click(460, 559)
                click(122, 512)
                key("End")
                for _ in ".bak":
                    key("Backspace")
                click(440, 515)
                capture("renamed-upload-review")
                assert not (home / "remote-upload").exists()
                if args.verify_failure:
                    (home / args.verify_failure).touch()
                click(436, 512, 50)
                expect_file("closed-upload")
                if args.verify_failure == "deny-verify":
                    expect_file("denied-verify")
                else:
                    expect_file("verifying")
                    capture("verifying", 200)
                    expect_file("verified-close")
                capture(args.verify_failure or "uploaded", 800)
                assert (home / "remote-upload").read_bytes() == payload == source.read_bytes()
                click(911, 609)
                click(821, 559)
                click(898, 560)
                click(559, 512)
                key("Control+a")
                page.keyboard.type("copy.txt", delay=45)
                key("Enter")
                capture("copy-review")
                assert not (home / "Documents/copy.txt").exists()
                click(868, 512)
                expect_file("closed-download")
                assert expect_file("Documents/copy.txt").read_bytes() == bytes(range(256)) * 8
                capture("saved-copy", 950)
                assert saved.read_bytes() == edited
                click(911, 609)
                click(897, 187)
                listed("work")
                click(658, 451)
                click(821, 559)
                click(900, 559)
                click(868, 512)
                partial = expect_file("Documents/notes.txt")
                capture("running", 750)
                click(846, 610, 600)
                # Let the in-flight block finish before measuring the paused interval.
                capture("paused", 850)
                paused = partial.stat().st_size
                page.wait_for_timeout(900)
                assert partial.stat().st_size == paused and paused > 0
                key("Escape")
                capture("background")
                key("x")
                expect_file("received")
                key("Control+Shift+i")
                capture("activity", 800)
                assert partial.stat().st_size == paused
                click(578, 326, 1100)
                capture("resumed")
                assert partial.stat().st_size > paused
                click(506, 326, 900)
                capture("reopened", 800)
                if args.disconnect_transfer:
                    service.terminate()
                    service.wait(timeout=5)
                    capture("disconnected", 1600)
                else:
                    key("Escape")
                    page.wait_for_timeout(700)
                    key("Control+Shift+i")
                    page.wait_for_timeout(800)
                    click(578, 326, 1200)
                    frozen = partial.stat().st_size
                    capture("pulse-paused", 850)
                    assert partial.stat().st_size == frozen
                    click(650, 326)
                    expect_file("closed-slow")
                    capture("cancelled", 700)
                    assert partial.stat().st_size == frozen
                count = partial.stat().st_size
                assert 0 < count < 4 * 1024 * 1024
                assert partial.read_bytes() == (bytes(range(256)) * 16384)[:count]
                key("Escape")
                capture("returned", 800)
                if args.disconnect_transfer:
                    key("Control+Shift+i")
                    capture("offline-activity", 750)
                    assert partial.stat().st_size == count
                else:
                    key("q")
                    expect_file("finished")
                expect_auth(1)
                assert archive.read_bytes() == original and not known.exists()
                args.output.write_text(json.dumps(dict(authentications=1, shell_input=True,
                    downloaded=saved.stat().st_size, uploaded=len(payload), conflict_preserved=True,
                    upload_race_preserved=True, renamed_upload=True, saved_copy=True,
                    paused=paused, verify_fault=args.verify_failure, partial_bytes=count,
                    disconnected=args.disconnect_transfer)) + "\n")
                return
            page.mouse.move(660, 390)
            capture("hover")
            page.mouse.down()
            capture("pressed", 180)
            page.mouse.up()
            listed("reports")
            capture("loading", 80)
            capture("reports", 650)
            click(654, 280)
            click(185, 390)
            capture("both")
            click(821, 559)
            click(195, 282)
            click(389, 559)
            capture("properties")
            assert not (home / "listed-reports").exists()
            click(821, 559)
            click(389, 559)
            capture("return-to-list")
            click(822, 187)
            listed("work")
            capture("history")
            click(858, 187)
            listed("reports")
            capture("forward")
            click(604, 228)
            listed("work")
            capture("breadcrumb")
            click(558, 228)
            listed("root")
            capture("root-path")
            click(822, 187)
            listed("work")
            click(911, 228)
            key("Control+a")
            page.keyboard.type("/many", delay=40)
            click(929, 228)
            capture("cancel-path")
            assert not (home / "listed-many").exists()
            click(822, 187)
            listed("reports")
            click(897, 187)
            listed("work")
            capture("parent")
            click(644, 334)
            listed("denied")
            capture("denied")
            click(914, 555)
            listed("denied")
            capture("retried")
            click(911, 228)
            key("Control+a")
            page.keyboard.type("/work/empty", delay=40)
            capture("typing")
            key("Enter")
            listed("empty")
            capture("empty")
            click(929, 560)
            capture("new-folder")
            page.keyboard.type("../archive", delay=45)
            key("Enter")
            capture("invalid")
            assert not (home / "archive").exists()
            key("Control+a")
            page.keyboard.type("archive", delay=45)
            key("Enter")
            listed("empty")
            assert (home / "archive").is_dir()
            capture("created")
            click(494, 560)
            page.keyboard.type("Local", delay=45)
            key("Enter")
            assert expect_file("Documents/Local").is_dir()
            capture("created-both")
            click(894, 560)
            page.keyboard.type("archive", delay=45)
            key("Enter")
            capture("duplicate")
            assert not (home / "listed-empty").exists()
            key("Control+a")
            page.keyboard.type("draft.txt", delay=45)
            if args.dark:
                (home / "hold-refresh").touch()
            key("Enter")
            listed("empty")
            if args.dark:
                capture("refresh-pending")
                capture("refresh-timeout", 15700)
                click(902, 560)
                listed("empty")
            assert (home / "draft.txt").read_bytes() == b""
            capture("new-file")
            click(894, 560)
            page.keyboard.type("blocked.txt", delay=45)
            key("Enter")
            expect_file("denied-write").unlink()
            capture("denied-write")
            click(902, 560)
            listed("empty")
            assert not (home / "denied-write").exists()
            click(457, 560)
            page.keyboard.type("local.txt", delay=45)
            key("Enter")
            assert expect_file("Documents/local.txt").read_bytes() == b""
            capture("files-created")
            assert (home / "Documents" / "备忘.txt").read_text() == "sample"
            # A different writer wins after listing and before exclusive open.
            for x, path in [(457, home / "Documents" / "race.txt"), (894, home / "race.txt")]:
                click(x, 560)
                page.keyboard.type("race.txt", delay=45)
                path.write_bytes(b"z" * 2048)
                key("Enter")
            assert expect_file("attempts").read_bytes() == b"x"
            capture("conflicts", 900)
            click(465, 560)
            click(902, 560)
            listed("empty")
            capture("refreshed")
            assert (home / "attempts").read_bytes() == b"x"
            assert (home / "race.txt").read_bytes() == b"z" * 2048
            assert (home / "Documents" / "race.txt").read_bytes() == b"z" * 2048
            click(641, 282)
            listed("archive-open")
            click(897, 187)
            listed("empty")
            click(897, 187)
            listed("work")
            click(162, 608)
            capture("dotfiles")
            click(638, 451)
            capture("selected")
            click(820, 559)
            capture("dotfile-properties")
            click(162, 608)
            capture("dotfile-hidden")
            click(932, 187)
            listed("work")
            click(911, 228)
            key("Control+a")
            page.keyboard.type("/sparse", delay=40)
            key("Enter")
            listed("sparse")
            capture("sparse")
            assert not list(home.glob("looked-*"))
            click(640, 334)
            expect_file("looked-link")
            click(820, 559)
            capture("link")
            assert not (home / "listed-followed").exists()
            click(895, 559)
            click(640, 390)
            expect_file("looked-unknown")
            capture("unknown")
            click(902, 560)
            listed("sparse")
            click(637, 282)
            expect_file("looked-folder")
            listed("resolved")
            capture("resolved")
            click(911, 228)
            key("Control+a")
            page.keyboard.type("/many", delay=40)
            key("Enter")
            listed("many")
            capture("many", 1900)
            page.mouse.move(753, 477)
            page.mouse.wheel(0, 800000)
            page.wait_for_timeout(850)
            click(673, 499)
            capture("scrolled")
            click(786, 187)
            page.keyboard.type("nomatch", delay=65)
            capture("no-match")
            key("Control+a")
            page.keyboard.type("REPORT-09999", delay=60)
            page.wait_for_timeout(400)
            key("Enter")
            capture("last")
            assert not (home / "listed-many").exists()
            page.mouse.move(1040, 693)
            page.mouse.down()
            page.wait_for_timeout(150)
            page.mouse.move(450, 693, steps=18)
            page.wait_for_timeout(150)
            page.mouse.up()
            capture("minimum", 800)
            key("Escape")
            capture("back")
            key("x")
            expect_file("received")
            key("q")
            expect_file("finished")
            expect_auth(1)
            assert archive.read_bytes() == original and not known.exists()
            args.output.write_text(json.dumps(dict(authentications=1, shell_input=True, created_both=True, empty_files=True, preserved_conflicts=True, retried_denial=True, sparse_lstat=True,
                                                   stalled_refresh=args.dark)) + "\n")
            return
        if args.agent:
            return check_agent(page, args, home, capture, key, click, expect_file, archive, original, known)
        key("Escape")
        capture("cancelled")
        hosts()
        review()
        start()
        assert not (home / "auth-count").exists()
        assert not known.exists()
        click(514, 500)
        capture("rejected")
        assert not (home / "auth-count").exists() and not known.exists()
        review()
        start()
        capture("second")
        click(514, 550, 1100)
        capture("terminal")
        key("x")
        expect_file("received")
        capture("input")
        assert int(expect_file("resized").read_text()) > 20000
        expect_auth(1)
        assert not known.exists()
        key("q")
        capture("exit", 900)
        click(797, 76)
        hosts()
        review()
        start()
        capture("dark")
        click(514, 594, 1200)
        expect_auth(2)
        capture("saved", 800)
        saved = known.read_bytes()
        assert f"[127.0.0.1]:{port} ssh-ed25519 ".encode() in saved
        (home / "received").unlink()
        key("x")
        expect_file("received")
        key("q")
        capture("second-exit", 900)
        (home / "deny").touch()
        hosts()
        review()
        start()
        capture("auth-error", 1900)
        expect_auth(3)
        (home / "deny").unlink()
        click(501, 350)
        capture("known", 900)
        expect_auth(4)
        click(950, 77)
        capture("disconnect")
        key("Escape")
        page.wait_for_timeout(400)
        (home / "received").unlink()
        key("x")
        expect_file("received")
        (home / "finished").unlink(missing_ok=True)
        click(950, 77)
        click(641, 410)
        capture("closed", 900)
        expect_file("finished")
        (home / "finished").unlink()
        (home / "opened").unlink()
        (home / "delay").touch()
        hosts()
        review()
        start()
        expect_auth(5)
        expect_file("auth-pending")
        capture("connecting", 100)
        click(510, 330)
        (home / "delay").unlink()
        expect_file("finished")
        capture("aborted", 600)
        assert not (home / "opened").exists()
        (home / "rotate").touch()
        review()
        start()
        capture("changed", 900)
        assert expect_file("auth-count").read_text() == "5"
        assert archive.read_bytes() == original and known.read_bytes() == saved
        storage = (home / "default/storage.json").read_bytes()
        assert "recentLocalShell" not in json.loads(storage)
        for source in [saved, storage, os.pread(log.fileno(), os.fstat(log.fileno()).st_size, 0)]:
            assert all(marker not in source for marker in [password.encode(), b"samplecredential9", b"synthetic private note", b"Session ready", b"Input received"])
        args.output.write_text(json.dumps({"authentications": 5, "cancelled_before_shell": True, "input_received": True,
                                          "unchanged_vault": True, "unchanged_pin": True,
                                          "plaintext_markers": False}) + "\n")
    finally:
        if peer is not None:
            peer.terminate()
            peer.wait(timeout=5)
        service.terminate()
        service.wait(timeout=5)


def check_vault(page, args, home, log):
    key = page.keyboard.press
    click = page.mouse.click
    def capture(name, delay=450):
        page.wait_for_timeout(delay)
        page.screenshot(path=str(args.output.with_suffix("." + name + ".png")),
                        clip=dict(x=0, y=0, width=1080, height=710))
    page.wait_for_function("""() => Array.from(document.querySelectorAll("div"))
        .some(el => el.offsetWidth > 780 && el.offsetHeight > 400)""", timeout=30000)
    page.wait_for_timeout(1250)
    if args.quick_connect or args.space_files:
        key("Control+Shift+h")
        capture("home", 750)
        if not args.quick_connect:
            click(62, 180)
    else:
        key("Control+Shift+o")
    capture("unlock")
    password = "syntheticvault42"
    credential = "samplecredential9"
    def fill(y, value):
        click(460,y)
        page.wait_for_timeout(100)
        page.keyboard.type(str(value), delay=22)
    if args.ssh:
        return check_ssh(page, args, home, log, capture, password)
    if args.directory:
        return check_directory(page,args,home,log,capture,password)
    if args.catalog:
        vault = home / "dev.zeterm.desktop"
        vault.mkdir(exist_ok=True)
        (vault / "vault.age").write_bytes(args.catalog.read_bytes())
        fill(308,password)
        click(485,355)
        wait_for_vault(page, capture)
        capture("unlocked",450)
        click(511,417)
        capture("all",1100)
        click(382,242)
        capture("favorites")
        click(475,242)
        capture("descending")
        click(455,206)
        page.wait_for_timeout(250)
        key("#")
        page.keyboard.type("env_0001", delay=45)
        capture("not-prefix")
        page.keyboard.type("0", delay=45)
        capture("exact")
        key("Control+a")
        key("Backspace")
        page.wait_for_timeout(350)
        click(475,242)
        page.wait_for_timeout(300)
        click(382,242)
        page.wait_for_timeout(500)
        page.mouse.move(479,395)
        page.mouse.wheel(0,4800)
        capture("scroll",800)
        click(455,206)
        page.wait_for_timeout(250)
        page.keyboard.type("env_09999",delay=45)
        capture("single",850)
        page.mouse.click(455,311)
        capture("chosen",600)
        return
    page.mouse.move(380,498)
    capture("hover")
    page.mouse.down()
    capture("pressed",180)
    page.mouse.up()
    capture("create")
    fill(309, password)
    click(469,495)
    capture("mismatch")
    fill(377,password)
    fill(451,credential)
    capture("masked")
    click(469,495)
    capture("working",140)
    original = home / "dev.zeterm.desktop" / "vault.age"
    def saved(path):
        deadline = time.monotonic() + 10
        while not path.exists():
            if time.monotonic() > deadline:
                capture("failure")
                raise RuntimeError("Encrypted file not committed")
            page.wait_for_timeout(80)
        page.wait_for_timeout(350)
    saved(original)
    capture("created")
    if args.hosts:
        return check_hosts(page,args,home,log,capture,password,original)
    backup = home / "backup.age"
    fill(320, backup)
    click(506,370)
    saved(backup)
    capture("backup")
    assert original.read_bytes() == backup.read_bytes()
    click(521,252)
    capture("locked")
    fill(308, "incorrect")
    click(476,355)
    capture("incorrect",1800)
    fill(308,password)
    click(510,402)
    capture("once",2100)
    click(525,253)
    page.wait_for_timeout(500)
    click(506,451)
    capture("device",1100)
    key("Escape")
    page.wait_for_timeout(450)
    click(796,76)
    page.wait_for_timeout(450)
    key("Control+Shift+o")
    page.wait_for_timeout(450)
    click(680,498)
    capture("restore")
    restored = home / "restored.age"
    corrupt = home / "truncated.age"
    encrypted = original.read_bytes()
    assert encrypted.startswith(b"age-encryption.org/v1\n")
    corrupt.write_bytes(encrypted[:-19])
    fill(236, corrupt)
    fill(308, restored)
    fill(376, password)
    click(487,425)
    capture("corrupt",2200)
    assert not restored.exists()
    fill(236, backup)
    fill(376, password)
    click(487,425)
    saved(restored)
    capture("restored")
    assert original.read_bytes() == backup.read_bytes() == restored.read_bytes()
    # Test the real 60-second release timeout, not a reduced probe-only policy.
    capture("expired",61500)
    # Recovery must require a fresh explicit unlock. Verify the restored vault
    # by exporting a second identical ciphertext after reauthentication.
    fill(307,password)
    click(488,356)
    capture("reopened",2200)
    again = home / "again.age"
    fill(320,again)
    click(511,370)
    saved(again)
    assert again.read_bytes() == encrypted
    values = [password.encode(),credential.encode()]
    for path in home.rglob("*"):
        if path.is_file() and path != home / "probe" and not path.is_symlink():
            assert not any(v in path.read_bytes() for v in values)
    assert not any(v in os.pread(log.fileno(),os.fstat(log.fileno()).st_size,0) for v in values)
    result = dict(ciphertext_bytes=len(encrypted), copies_equal=4,
                  corrupt_rejected=True, fixture_in_files_or_log=False)
    args.output.write_text(json.dumps(result,indent=2)+"\n")
    print(result)


def main():
    from playwright.sync_api import sync_playwright
    parser = argparse.ArgumentParser()
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--tour", action="store_true")
    mode.add_argument("--large-vault", action="store_true")
    mode.add_argument("--ssh", nargs=2, type=Path, metavar=("SERVER", "VAULT"), help="desktop_fixture and directory_fixture executables")
    mode.add_argument("--directory", type=Path, help="path to the synthetic directory_fixture executable")
    mode.add_argument("--catalog", type=Path, help="encrypted synthetic catalog_fixture archive")
    mode.add_argument("--hosts", action="store_true")
    mode.add_argument("--vault", action="store_true")
    mode.add_argument("--idle", action="store_true", help="measure a 5-minute idle shell after 60 s warmup")
    mode.add_argument("--large-paste", action="store_true", help="capture 200%% font confirmation dialogs")
    mode.add_argument("--find", action="store_true")
    mode.add_argument("--drag", action="store_true")
    mode.add_argument("--spaces", action="store_true")
    mode.add_argument("--rapid-spaces", action="store_true", help="interrupt successive management page transitions")
    mode.add_argument("--tab-close", action="store_true")
    mode.add_argument("--tab-lifecycle", action="store_true")
    mode.add_argument("--dock", action="store_true")
    mode.add_argument("--paste", action="store_true")
    mode.add_argument("--zoom", action="store_true")
    mode.add_argument("--specimen", action="store_true")
    mode.add_argument("--palette", action="store_true")
    mode.add_argument("--widths", action="store_true")
    mode.add_argument("--bands", action="store_true", help="profile a background-only repaint workload")
    mode.add_argument("--switch", action="store_true")
    mode.add_argument("--split", choices=("right", "down"))
    mode.add_argument("--lifecycle", action="store_true")
    mode.add_argument("--restore", action="store_true")
    mode.add_argument("--selection-style", action="store_true")
    mode.add_argument("--tabs", action="store_true")
    mode.add_argument("--settings", action="store_true")
    mode.add_argument("--workspace", action="store_true")
    mode.add_argument("--guide", action="store_true")
    mode.add_argument("--quick-open", action="store_true")
    mode.add_argument("--compose", action="store_true")
    parser.add_argument("--dark", action="store_true", help="start a returning desktop session in dark mode")
    parser.add_argument("--disconnect-transfer", action="store_true")
    parser.add_argument("--verify-failure", choices=("mismatch", "deny-verify"))
    parser.add_argument("--batch-upload", action="store_true")
    parser.add_argument("--batch", action="store_true")
    parser.add_argument("--queue", action="store_true")
    parser.add_argument("--transfer", action="store_true", help="verify SFTP copy, conflict and cancellation")
    parser.add_argument("--large-sftp", action="store_true", help="exercise SFTP at 200%% font scale")
    parser.add_argument("--concurrent-downloads", action="store_true", help="interrupt one of two loopback downloads and reconnect")
    parser.add_argument("--quick-connect", action="store_true", help="connect without a vault to a loopback SSH fixture")
    parser.add_argument("--batch-hosts", action="store_true", help="review two hosts and reopen a tagged vault")
    parser.add_argument("--inspect-groups", action="store_true", help="browse a nested host group before the two-session check")
    parser.add_argument("--inspect-hosts", action="store_true", help="inspect and duplicate hosts before the two-session SSH check")
    parser.add_argument("--multi-remote", action="store_true", help="verify two live isolated SSH and SFTP sessions")
    parser.add_argument("--space-files", action="store_true", help="follow the floating rail into loopback SSH and SFTP")
    parser.add_argument("--sftp", action="store_true", help="exercise SFTP on the active SSH transport")
    parser.add_argument("--agent", choices=("ed25519", "rsa"), help="use a temporary OpenSSH agent with --ssh")
    parser.add_argument("--data-uri", action="store_true", help="use GTK Broadway's built-in data URI texture transport for --switch")
    parser.add_argument("--display-trace", action="store_true", help="time Broadway command batches during --switch")
    parser.add_argument("--fps", action="store_true", help="capture NSH frame costs alongside marker timings")
    parser.add_argument("output", type=Path)
    parser.add_argument("--binary", type=Path, default=Path("target/release/zeterm"))
    parser.add_argument("--idle-sessions", type=int, choices=(1, 10), default=1)
    parser.add_argument("--keys", type=int, default=1000)
    parser.add_argument("--seconds", type=int, default=60)
    args = parser.parse_args()
    args.spaces |= args.rapid_spaces
    args.drag |= args.spaces or args.dock or args.tab_lifecycle or args.tab_close
    if args.verify_failure or args.disconnect_transfer:
        args.transfer = True
    if args.batch_upload:
        args.batch = True
    if args.large_sftp or args.transfer or args.queue or args.batch:
        args.sftp = True
    args.multi_remote |= args.concurrent_downloads or args.inspect_hosts or args.inspect_groups or args.batch_hosts
    args.space_files |= args.multi_remote
    if args.quick_connect and (not args.ssh or args.sftp or args.space_files):
        parser.error("--quick-connect requires a dedicated --ssh run")
    if args.space_files:
        if args.sftp or not args.ssh or args.agent:
            parser.error("--space-files requires --ssh fixtures and a dedicated run")
    if args.sftp and (not args.ssh or args.agent):
        parser.error("--sftp requires --ssh and password authentication")
    if args.agent and not args.ssh:
        parser.error("--agent requires --ssh")
    if args.data_uri and not args.switch:
        parser.error("--data-uri requires --switch")
    if args.display_trace and not args.switch:
        parser.error("--display-trace requires --switch")
    if args.fps and any((args.idle, args.large_paste, args.drag and not args.spaces, args.find, args.paste, args.zoom, args.palette, args.specimen,
                         args.widths, args.large_vault, args.ssh, args.directory, args.catalog, args.hosts, args.vault, args.lifecycle, args.restore, args.split, args.tabs, args.selection_style, args.settings, args.workspace,
                         args.guide, args.quick_open, args.compose)):
        parser.error("--fps requires replay, --spaces or --switch")
    assert 0 < args.keys and 0 < args.seconds and args.keys + 64 * args.seconds < 65536
    args.output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp, sync_playwright() as pw:
        home = Path(tmp)
        if not args.tour:
            (home / "default").mkdir()
            prefs = {"welcomeSeenV1": "1"}
            if args.dark:
                prefs["appearance"] = "dark"
            (home / "default/storage.json").write_text(json.dumps(prefs))
        shell = home / "probe"
        shell.write_bytes(Path(__file__).read_bytes())
        shell.chmod(0o700)
        browser = pw.chromium.launch()
        page = browser.new_page(viewport=dict(width=1520, height=1040))
        # Separate both Broadway's HTTP port and GTK display per probe. A
        # second daemon using the same display can detach a running client.
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            port = str(sock.getsockname()[1])
        display = ":" + port
        server = subprocess.Popen(["gtk4-broadwayd", "-a", "127.0.0.1", "-p", port, display],
                                  stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        app = None
        try:
            assert b"Listening" in server.stdout.readline()
            if args.fps and args.switch:
                page.add_init_script(OBSERVE_PACKETS)
            query = "/?datauri" if args.data_uri else "/"
            page.goto(f"http://127.0.0.1:{port}{query}")
            if args.data_uri and not page.evaluate("window.useDataUrls === true"):
                raise RuntimeError("Broadway did not enable data URI textures")
            if args.display_trace:
                page.evaluate(DISPLAY_TIMINGS)
            env = dict(PATH="/usr/bin:/bin", HOME=tmp, XDG_DATA_HOME=tmp, LANG="C.UTF-8",
                       GDK_BACKEND="broadway", BROADWAY_DISPLAY=display, GSK_RENDERER="broadway",
                       XDG_CACHE_HOME=str(Path.home() / ".cache"), SHELL=str(shell),
                       BLOCKS=str(args.seconds * 64), ZETERM_PROBE="1")
            if args.agent:
                env["SSH_AUTH_SOCK"] = str(home / "agent.sock")
            if args.tour:
                env["CHECK_TOUR"] = "1"
            if args.tour or args.ssh or args.directory or args.catalog or args.hosts or args.vault or args.large_vault:
                env.update(DBUS_SESSION_BUS_ADDRESS="unix:path=/dev/null", XDG_CONFIG_HOME=tmp)
            if args.idle:
                env.pop("ZETERM_PROBE")
                env.update(SHELL="/bin/sh", PS1="zeterm$ ")
            if args.compose:
                env["CHECK_COMPOSE"] = "1"
            if args.bands:
                env["CHECK_BANDS"] = "1"
            if args.switch:
                env["CHECK_SWITCH"] = "1"
            if args.lifecycle:
                env["CHECK_LIFECYCLE"] = "1"
            if args.restore:
                env["CHECK_LAYOUT"] = "1"
            if args.tabs or args.split or args.selection_style:
                env["CHECK_TABS"] = "1"
            if args.workspace:
                env["CHECK_WORKSPACE"] = "1"
            if args.quick_open or args.guide:
                env["CHECK_QUICK_OPEN"] = "1"
            if args.large_paste or args.large_vault or args.large_sftp:
                large_fonts(home, env)
            if args.find:
                env["CHECK_FIND"] = "1"
            if args.find or args.drag or args.paste or args.large_paste:
                env["CHECK_PASTE"] = "1"
            if args.zoom or args.settings:
                env["CHECK_ZOOM"] = "1"
            if args.palette or args.specimen:
                env["CHECK_PALETTE"] = "1"
            if args.widths:
                env["CHECK_WIDTHS"] = "1"
            if args.fps:
                env.update(NSH_FPS="hidden", RUST_LOG="nsh::fps=info")
            with diagnostic_log() as log:
                app = subprocess.Popen([args.binary.resolve()], cwd=home, env=env,
                                       stderr=None if (args.drag and not args.fps) or args.paste or args.large_paste or args.zoom or args.palette or args.widths or args.compose or args.quick_open or args.guide or args.workspace else log)
                if args.tour:
                    check_tour(page, args, home, False)
                    app.terminate()
                    app.wait(timeout=5)
                    page.wait_for_timeout(500)
                    large_fonts(home, env)
                    app = subprocess.Popen([args.binary.resolve()], cwd=home, env=env, stderr=log)
                    return check_tour(page, args, home, True)
                if args.large_vault:
                    return check_large_vault(page, args)
                if args.ssh or args.directory or args.catalog or args.hosts or args.vault:
                    return check_vault(page, args, home, log)
                if args.restore:
                    old = check_layout(page, args, home, app, False)
                    app.kill()
                    app.wait(timeout=5)
                    (home / "restart").touch()
                    page.wait_for_timeout(450)
                    app = subprocess.Popen([args.binary.resolve()], cwd=home, env=env, stderr=log)
                    new = check_layout(page, args, home, app, True)
                    assert new["layout"] == old["layout"]
                    assert new["grids"] == old["grids"], (old["grids"], new["grids"])
                    app.terminate()
                    app.wait(timeout=5)
                    page.wait_for_timeout(450)
                    large_fonts(home, env)
                    app = subprocess.Popen([args.binary.resolve()], cwd=home, env=env, stderr=log)
                    check_large_activity(page, args, home, app)
                    print("Restart: no auto-launch, focus C, input isolation, sizes:", old, new["grids"])
                    args.output.write_text(json.dumps(dict(before=old, after=new), indent=2) + "\n")
                    return
                if args.idle:
                    return measure_idle(page, args, home, app)
                measure(page, args, home, log)
                if args.workspace:
                    app.terminate()
                    app.wait(timeout=5)
                    page.wait_for_timeout(500)
                    app = subprocess.Popen([args.binary.resolve()], cwd=home, env=env)
                    check_restored_workspace(page, args, home)
                if args.fps:
                    log.seek(0)
                    timings = [line.split(b"] fps ", 1)[1] for line in log
                               if b"nsh::fps" in line and b"] fps " in line]
                    if not timings:
                        raise RuntimeError("No NSH frame timings")
                    args.output.with_suffix(".fps.txt").write_bytes(b"".join(timings))
        finally:
            for process in [app, server]:
                if process:
                    process.terminate()
                    try:
                        process.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        process.kill()
                        process.wait(timeout=5)
            browser.close()


if __name__ == "__main__":
    if os.getenv("ZETERM_PROBE") == "1":
        fixture()
    else:
        main()
