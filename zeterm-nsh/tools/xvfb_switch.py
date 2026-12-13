#!/usr/bin/env python3
"""Linux GTK switch replay on a private Xvfb framebuffer, without Broadway."""
import argparse
from contextlib import contextmanager
import json
import mmap
import os
from pathlib import Path
import secrets
import struct
import subprocess
import tempfile
import time
import zlib

from broadway_probe import diagnostic_log, marker, percentile


def gtk_call(thread):
    # Only classify write targets on x86-64. Never persist paths or raw arguments.
    try:
        fields = (thread / "syscall").read_text().split()
        number = fields[0]
        if os.uname().machine == "x86_64" and number in ("1", "18", "20"):
            fd = int(fields[1], 16)
            target = os.readlink(thread / "fd" / str(fd))
            kind = ("stderr" if fd == 2 else "socket" if target.startswith("socket:")
                    else "memfd" if target.startswith("/memfd:") else "other")
            return f"{number}:{kind}"
        return number
    except (OSError, IndexError, ValueError):
        return "unavailable"


def wait_for(check, timeout=5):
    until = time.monotonic() + timeout
    while time.monotonic() < until:
        value = check()
        if value:
            return value
        time.sleep(.002)
    raise RuntimeError(f"Timeout: {check}")


def save_screen(path, screen, offset, stride, width, height):
    """Encode only the synthetic window on the private, little-endian XRGB display."""
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    pixels = bytearray()
    for row in range(height):
        start = offset + row * stride
        source = screen[start:start + width * 4]
        rgb = bytearray(width * 3)
        rgb[0::3], rgb[1::3], rgb[2::3] = source[2::4], source[1::4], source[0::4]
        pixels.append(0)
        pixels.extend(rgb)
    header = struct.pack(">2I5B", width, height, 8, 2, 0, 0, 0)
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
                     + chunk(b"IDAT", zlib.compress(pixels)) + chunk(b"IEND", b""))


@contextmanager
def key_driver(env, library):
    if not library:
        def key(name):
            subprocess.check_output(["xdotool", "key", "--delay", "0", name],
                                    env=env, text=True, timeout=6)
        yield key
        return

    # Reuse one connection to the private server. Like xdotool key --delay 0,
    # window 0 means the focused window, with real XTEST key events.
    import ctypes as c
    xdo = c.CDLL(library)
    xdo.xdo_new.argtypes = [c.c_char_p]
    xdo.xdo_new.restype = c.c_void_p
    xdo.xdo_free.argtypes = [c.c_void_p]
    xdo.xdo_free.restype = None
    send = xdo.xdo_send_keysequence_window
    send.argtypes = [c.c_void_p, c.c_ulong, c.c_char_p, c.c_uint]
    send.restype = c.c_int
    previous = os.environ.get("XAUTHORITY")
    try:
        os.environ["XAUTHORITY"] = env["XAUTHORITY"]
        connection = xdo.xdo_new(env["DISPLAY"].encode())
    finally:
        if previous is None:
            del os.environ["XAUTHORITY"]
        else:
            os.environ["XAUTHORITY"] = previous
    if not connection:
        raise RuntimeError("Could not open private Xvfb display")

    def dispatch(name):
        if send(connection, 0, name.encode("ascii"), 0):
            raise RuntimeError(f"libxdo failed: {name}")

    try:
        yield dispatch
    finally:
        xdo.xdo_free(connection)


def run(args, home, env, screen):
    def xdo(*commands):
        return subprocess.check_output(["xdotool", *commands], env=env, text=True, timeout=6).strip()

    (home / "default").mkdir()
    (home / "default/storage.json").write_text('{"welcomeSeenV1":"1"}')
    shell = home / "probe"
    shell.write_bytes(Path(__file__).with_name("broadway_probe.py").read_bytes())
    shell.chmod(0o700)
    app_env = dict(HOME=str(home), XDG_DATA_HOME=str(home), DISPLAY=env["DISPLAY"],
                   XAUTHORITY=env["XAUTHORITY"], LANG="C.UTF-8", PATH="/usr/bin:/bin",
                   GDK_BACKEND="x11", GSK_RENDERER="cairo", SHELL=str(shell),
                   CHECK_SWITCH="1", BLOCKS="3840", ZETERM_PROBE="1")
    if args.trace:
        app_env.update(NSH_FPS="hidden", RUST_LOG="nsh::fps=info")
    with diagnostic_log() as log, key_driver(env, args.libxdo) as key:
        app = subprocess.Popen([args.binary.resolve()], cwd=home, env=app_env, stderr=log)
        try:
            win = xdo("search", "--sync", "--onlyvisible", "--pid", str(app.pid)).splitlines()[0]
            xdo("windowfocus", "--sync", win)
            time.sleep(.5)
            key("ctrl+shift+t")
            wait_for(lambda: (home / "primary").exists())
            time.sleep(.3)
            key("ctrl+shift+t")
            time.sleep(.7)
            fields = struct.unpack_from(">25I", screen)
            assert fields[1] == 7 and fields[7] == 0 and fields[11] == 32
            assert fields[14:17] == (0xff0000, 0xff00, 0xff)
            offset = fields[0] + fields[19] * 12
            stride = fields[12]

            def sizes():
                children = {pid for p in Path(f"/proc/{app.pid}/task").glob("*/children")
                            for pid in p.read_text().split()}
                result = []
                for pid in children:
                    proc = Path("/proc") / pid
                    if not (proc / "cwd").samefile(home):
                        continue
                    with (proc / "fd/0").open("rb", buffering=0) as fd:
                        if os.isatty(fd.fileno()):
                            result.append(tuple(os.get_terminal_size(fd.fileno())))
                return result

            geom = dict(row.split("=") for row in xdo("getwindowgeometry", "--shell", win).splitlines())
            width, height = int(geom["WIDTH"]), int(geom["HEIGHT"])
            for _ in range(5):
                grids = sizes()
                if grids == [(144, 40)] * 2:
                    break
                print("Fit", width, height, grids)
                cols, rows = grids[0]
                width += round((144-cols)*8.43)
                height += (40-rows)*20
                xdo("windowsize", win, str(width), str(height))
                time.sleep(.7)
            else:
                raise RuntimeError("Could not fit both terminals")
            # Locate the eight-cell marker after GTK has finished resizing.
            pixel = screen.find(b"\xff\xff\x5d" + screen[offset+3:offset+4] + b"\xff\xff\x5d", offset)
            if pixel < 0:
                raise RuntimeError(f"Missing static marker: {fields}, {geom}")
            print("Marker", (pixel-offset) % stride // 4, (pixel-offset) // stride)
            pixel += 5 * stride + 8 * 4  # sample inside, away from the marker edges

            def mark():
                b, g, r = screen[pixel:pixel+3]
                return g * 256 + b if r == 93 else None

            assert mark() == 65535
            key("ctrl+Tab")
            wait_for(lambda: mark() == 0)
            time.sleep(.6)
            if args.trace:
                tasks = Path(f"/proc/{app.pid}/task")
                gtk = tasks / str(app.pid)
                engine = next(t for t in tasks.iterdir() if (t / "comm").read_text().strip() == "nsh-engine")

            def sched(thread):
                fields = (thread / "schedstat").read_text().split()
                return [int(field) / 1e6 for field in fields[:2]]

            trace = []
            samples = []
            epoch = time.monotonic()
            key("s")
            for i in range(100):
                time.sleep(max(0, epoch + (i + .5) * .6 - time.monotonic()))
                if args.trace:
                    before = sched(gtk)
                    engine_before = sched(engine)
                    stalls = []
                    calls = []
                    observed = []
                start = time.monotonic()
                key("ctrl+Tab")
                sent = previous = time.monotonic()
                previous_sample = start
                gap = 0

                def target():
                    nonlocal previous, previous_sample, gap
                    now = time.monotonic()
                    gap = max(gap, now - previous)
                    previous = now
                    n = mark()
                    if args.trace and now - previous_sample >= .1:
                        previous_sample = now
                        observed.append(round((now - start) * 1000, 3))
                        calls.append(gtk_call(gtk))
                        stalls.append([(t / "wchan").read_text().strip() for t in (gtk, engine)])
                    return n if n and (n == 65535) == (i % 2 == 0) else None

                try:
                    n = wait_for(target, 3)
                except RuntimeError:
                    if args.trace:
                        partial = dict(switch=i+1, samples=samples, trace=trace,
                                       stalled_at_100ms=stalls, gtk_calls=calls, observed_ms=observed, last_marker=mark(),
                                       gtk_delta_ms=[a-b for a,b in zip(sched(gtk), before)],
                                       engine_delta_ms=[a-b for a,b in zip(sched(engine), engine_before)])
                        args.output.with_suffix(".timeout.json").write_text(json.dumps(partial) + "\n")
                    raise
                end = time.monotonic()
                samples.append([n, (start-epoch)*1000, (end-epoch)*1000])
                if args.trace:
                    cpu, wait = (a-b for a, b in zip(sched(gtk), before))
                    work, queue = (a-b for a, b in zip(sched(engine), engine_before))
                    trace.append(dict(engine_cpu_ms=round(work, 3), engine_wait_ms=round(queue, 3),
                                      stalled_at_100ms=stalls, gtk_calls=calls, observed_ms=observed,
                                      driver_ms=round((sent-start)*1000, 3),
                                      poll_gap_ms=round(gap*1000, 3),
                                      gtk_cpu_ms=round(cpu, 3), runnable_wait_ms=round(wait, 3)))
            if (home / "elapsed").exists():
                raise RuntimeError("Switches exceeded stream")
            wait_for(lambda: (home / "cursor-ok").exists() and mark() == 3840)
            save_screen(args.output.with_suffix(".png"), screen, offset, stride, width, height)
            key("q")
            expected = 60 * 1048576 + len(marker(0)) + len(b"\033[6n")
            wait_for(lambda: f"zeterm parsed bytes: {expected}\n".encode() in
                     os.pread(log.fileno(), 4096, max(0, os.fstat(log.fileno()).st_size-4096)))
            key("ctrl+Tab")
            time.sleep(.3)
            key("q")
            wait_for(lambda: (home / "secondary-ok").exists())
            marks = [n for n, _, _ in samples[1::2]]
            assert all(a < b for a, b in zip(marks, marks[1:]))
            times = [end - start for _, start, end in samples]
            result = dict(switches=100, seconds=float((home / "elapsed").read_text()), parsed=expected,
                          final_marker=3840, cursor_ok=True, p50_ms=percentile(times, .5),
                          p95_ms=percentile(times, .95), p99_ms=percentile(times, .99), max_ms=max(times))
            print(result)
            data = dict(result=result, samples=samples, driver="libxdo" if args.libxdo else "xdotool")
            if args.trace:
                data["trace"] = trace
                lines = os.pread(log.fileno(), os.fstat(log.fileno()).st_size, 0).splitlines(True)
                frames = [line.split(b"] fps ", 1)[1] for line in lines
                          if b"nsh::fps" in line and b"] fps " in line]
                if not frames:
                    raise RuntimeError("Missing NSH frame timings")
                args.output.with_suffix(".fps.txt").write_bytes(b"".join(frames))
            args.output.write_text(json.dumps(data) + "\n")
        finally:
            app.terminate()
            app.wait(timeout=5)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("output", type=Path)
    parser.add_argument("--binary", type=Path, default=Path("target/release/zeterm"))
    parser.add_argument("--trace", action="store_true", help="capture GTK scheduling and NSH timings")
    parser.add_argument("--libxdo", metavar="SONAME", help="reuse libxdo instead of spawning xdotool for each key")
    args = parser.parse_args()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        home = Path(tmp)
        auth = home / "auth"
        auth.touch(mode=0o600)
        env = dict(os.environ, XAUTHORITY=str(auth))
        cookie = secrets.token_hex(16)

        def authorize(display):
            subprocess.run(["xauth", "source", "-"], input=f"add {display} . {cookie}\n",
                           env=env, text=True, check=True)

        authorize(":0")
        server = subprocess.Popen(["Xvfb", "-displayfd", "1", "-nolisten", "tcp", "-auth", auth,
                                   "-screen", "0", "1600x1100x24", "-fbdir", tmp],
                                  stdout=subprocess.PIPE, env=env, text=True)
        try:
            display = int(server.stdout.readline())
            env["DISPLAY"] = f":{display}"
            authorize(env["DISPLAY"])
            with (home / "Xvfb_screen0").open("rb") as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as screen:
                run(args, home, env, screen)
        finally:
            server.terminate()
            server.wait(timeout=5)


if __name__ == "__main__":
    main()
