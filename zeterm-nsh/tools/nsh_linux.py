#!/usr/bin/env python3
"""Run one Linux NSH command at a time and stop its build group on cancellation."""
import fcntl
import os
from pathlib import Path
import signal
import subprocess
import sys


def main():
    if len(sys.argv) < 2:
        sys.exit("Usage: python3 zeterm-nsh/tools/nsh_linux.py check|test|run [options]")
    app = Path(__file__).resolve().parents[1]
    target = app / "target"
    target.mkdir(exist_ok=True)
    with (target / ".nsh-command.lock").open("a+") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            lock.seek(0)
            sys.exit(f"NSH 正在运行（{lock.read().strip()}），请先结束该命令。")
        lock.seek(0)
        lock.truncate()
        lock.write(f"PID {os.getpid()}, nsh {sys.argv[1]}\n")
        lock.flush()

        env = dict(os.environ, CARGO_TARGET_DIR=str(target))
        env.setdefault("CARGO_BUILD_JOBS", "4")
        env.setdefault("CARGO_PROFILE_DEV_DEBUG", "0")
        proc = subprocess.Popen(["nsh", *sys.argv[1:]], cwd=app, env=env, start_new_session=True)

        def cancel(sig, _frame):
            try:
                os.killpg(proc.pid, sig)
            except ProcessLookupError:
                pass

        for sig in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
            signal.signal(sig, cancel)
        return proc.wait()


if __name__ == "__main__":
    sys.exit(main())