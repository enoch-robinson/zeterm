#!/usr/bin/env python3
"""Recompute per-run Broadway statistics from synthetic samples and NSH logs."""
import argparse
import json
import math
from pathlib import Path
from statistics import median

from broadway_probe import marker, percentile


def verify_idle(path, data):
    rows = data["samples"]
    if data["size"] != [144, 40] or len(rows) != 61:
        raise ValueError(f"{path}: expected 61 samples at 144x40")
    if any(len(row) != 5 or any(not math.isfinite(x) or x < 0 for x in row)
           or not row[2] or not row[4] for row in rows):
        raise ValueError(f"{path}: invalid time or process counters")
    duration = rows[-1][0] - rows[0][0]
    if duration < 300 or any(a[0] >= b[0] or a[1] > b[1] or a[3] > b[3]
                             for a, b in zip(rows, rows[1:])):
        raise ValueError(f"{path}: short sample or non-monotonic counters")
    cpu = [(rows[-1][j] - rows[0][j]) * 100 / duration for j in (1, 3)]
    peak = max(row[2] + row[4] for row in rows)
    if peak != data["peak_mib"] or not math.isclose(sum(cpu), data["cpu_pct"]):
        raise ValueError(f"{path}: idle summary does not match samples")
    return dict(run=path.stem, seconds=duration, app_cpu_pct=cpu[0], shell_cpu_pct=cpu[1],
                app_peak_mib=max(row[2] for row in rows), shell_peak_mib=max(row[4] for row in rows),
                peak_mib=peak)


def verify_switch(path, result, samples):
    blocks = result["final_marker"]
    expected = blocks * 16384 + len(marker(0)) + len(b"\033[6n")
    if not result["cursor_ok"] or not blocks or blocks % 64 or result["parsed"] != expected:
        raise ValueError(f"{path}: invalid cursor, marker or byte count")
    if len(samples) != 100 or result["switches"] != len(samples):
        raise ValueError(f"{path}: incomplete switch run")
    previous = last = 0
    times = []
    for index, (mark, start, end) in enumerate(samples):
        if not previous <= start < end or not math.isfinite(end):
            raise ValueError(f"{path}: overlapping or invalid switch timestamps")
        if index % 2:
            if not last < mark <= blocks:
                raise ValueError(f"{path}: stale or missing stream marker")
            last = mark
        elif mark != 65535:
            raise ValueError(f"{path}: missing static pane")
        previous = end
        times.append(end - start)
    metrics = {f"p{p}_ms": percentile(times, p / 100) for p in (50, 95, 99)}
    metrics["max_ms"] = max(times)
    if any(result[k] != v for k, v in metrics.items()):
        raise ValueError(f"{path}: switch summary does not match samples")
    return dict(run=path.stem, switches=len(times), parsed_bytes=expected, **metrics,
                over_100ms=sum(t > 100 for t in times),
                static_over_100ms=sum(t > 100 for t in times[::2]),
                stream_over_100ms=sum(t > 100 for t in times[1::2]),
                static_p95_ms=percentile(times[::2], .95), stream_p95_ms=percentile(times[1::2], .95))


def switch_profile(path, data):
    """Separate rolling NSH statistics from browser-clock packet observations."""
    lines = path.with_suffix(".fps.txt").read_text().splitlines()
    stats = {}
    for phase in ("frame", "layout", "paint", "snapshot", "drain", "core"):
        p95 = [float(line.split(f" {phase} ")[1].split()[0].split("/")[2]) for line in lines]
        stats[phase] = dict(median_window_p95_ms=round(median(p95), 3),
                            worst_window_p95_ms=max(p95))
    if "large_frames" in data:
        arrivals, remaining = [], []
        for _, start, end in data["samples"][1::2]:
            # A large packet is a proxy, not a decoded or acknowledged frame.
            first = next((t for t, _ in data["large_frames"] if start <= t <= end), None)
            if first is not None:
                arrivals.append(first - start)
                remaining.append(end - first)
        stats["matched_stream_switches"] = len(arrivals)
        if arrivals:
            stats.update(first_packet_p95_ms=percentile(arrivals, .95),
                         after_packet_p95_ms=percentile(remaining, .95))
    return stats


def display_profile(path, samples, batches):
    """Only attribute batches whose arrival and DOM work fit the same switch."""
    if not batches or any(len(row) != 5 or not all(math.isfinite(t) for t in row)
                          or row != sorted(row) for row in batches):
        raise ValueError(f"{path}: invalid Broadway command timings")
    stages = {key: [] for key in ("to_message", "dispatch_wait", "parse", "batch_wait", "dom", "to_marker")}
    for _, start, end in samples[1::2]:
        matches = [row for row in batches if start <= row[0] and row[-1] <= end]
        if len(matches) != 1:
            continue
        times = [start, *matches[0], end]
        for values, a, b in zip(stages.values(), times, times[1:]):
            values.append(b-a)
    count = len(stages["to_message"])
    return dict(matched=count, p95_ms={k: percentile(v, .95) for k, v in stages.items() if v})


def switch_driver(path, samples, trace):
    """Driver return is a sampling boundary, not necessarily the time GTK got the key."""
    if len(trace) != len(samples):
        raise ValueError(f"{path}: missing switch diagnostics")
    durations = []
    for row, (_, start, end) in zip(trace, samples):
        driver = row["driver_ms"]
        if not 0 <= driver <= end - start + .001:
            raise ValueError(f"{path}: invalid driver duration")
        durations.append(driver)
        if "observed_ms" not in row:
            continue  # older probes recorded wait points without timestamps
        at = row["observed_ms"]
        if (not len(at) == len(row["stalled_at_100ms"]) == len(row["gtk_calls"])
                or any(not driver <= t <= end-start+.001 for t in at)
                or any(b-a < 99.999 for a, b in zip([0]+at, at))):
            raise ValueError(f"{path}: inconsistent stall observations")
    slowest = max(range(len(samples)), key=lambda i: samples[i][2] - samples[i][1])
    return dict(p95_ms=percentile(durations, .95), max_ms=max(durations),
                slowest_switch=slowest+1, at_slowest_ms=durations[slowest])


def verify_spaces(path, layout):
    """Compare rolling GTK work times with budgets, not physical presentation."""
    if layout.get("ids") != [1, 2, 3] or layout.get("selected") != 3:
        raise ValueError(f"{path}: expected three panes with pane 3 selected")
    rows = []
    for line in path.with_suffix(".fps.txt").read_text().splitlines():
        mean, p50, p95, peak = map(float, line.split(" frame ")[1].split()[0].split("/"))
        if not (0 <= mean <= peak and 0 <= p50 <= p95 <= peak and math.isfinite(peak)):
            raise ValueError(f"{path}: invalid NSH frame costs")
        if peak:
            rows.append((p95, peak))
    if not rows:
        raise ValueError(f"{path}: missing frame samples")
    worst = max(p95 for p95, _ in rows)
    return dict(run=path.stem, windows=len(rows), worst_window_frame_p95_ms=worst,
                max_frame_ms=max(peak for _, peak in rows),
                windows_over_budget={hz: sum(p95 > 1000 / hz for p95, _ in rows)
                                     for hz in (60, 120, 144)})


def verify(path):
    data = json.loads(path.read_text())
    if "ids" in data and "groups" in data:
        return verify_spaces(path, data)
    if "size" in data:
        return verify_idle(path, data)
    result, samples = data["result"], data["samples"]
    if "switches" in result:
        metrics = verify_switch(path, result, samples)
        if "textures" in data:
            if data["textures"] not in ("blob", "datauri"):
                raise ValueError(f"{path}: unknown Broadway texture transport")
            metrics["textures"] = data["textures"]
        if "display_timings" in data:
            metrics["display"] = display_profile(path, samples, data["display_timings"])
        if "driver" in data:
            metrics["driver"] = data["driver"]
        if "trace" in data:
            metrics["driver_timing"] = switch_driver(path, samples, data["trace"])
        if path.with_suffix(".fps.txt").exists():
            metrics["profile"] = switch_profile(path, data)
        return metrics
    keys = result["keys"]
    blocks, remainder = divmod(result["bytes"], 16384)
    if remainder or not blocks or not result["cursor_ok"]:
        raise ValueError(f"{path}: incomplete stream or invalid cursor")
    expected = result["bytes"] + sum(len(marker(n)) for n in range(keys + 1)) + len(b"\033[6n")
    if result["parsed_total_bytes"] != expected or result["expected_total_bytes"] != expected:
        raise ValueError(f"{path}: unexpected parser byte count (expected {expected})")
    if [row[0] for row in samples[:keys + 1]] != list(range(keys + 1)):
        raise ValueError(f"{path}: missing key echo")
    if samples[-1][0] != keys + blocks:
        raise ValueError(f"{path}: missing final marker")
    if any(a[0] >= b[0] or a[1] > b[1] for a, b in zip(samples, samples[1:])):
        raise ValueError(f"{path}: non-monotonic sequence or clock")
    latency = [row[2] for row in samples[1:keys + 1]]
    times = [row[1] for row in samples[keys + 1:]]
    first = times[0] - result["stream_start_ms"]
    intervals = [b - a for a, b in zip(times, times[1:])]
    metrics = dict(key_p95_ms=percentile(latency, .95), key_p99_ms=percentile(latency, .99),
                   frames=len(times), interval_p95_ms=percentile(intervals, .95) if intervals else None,
                   longest_gap_ms=round(max([first, *intervals]), 3))
    for name, value in metrics.items():
        if result[name] != value:
            raise ValueError(f"{path}: {name} does not match samples")
    frames = [list(map(float, line.split(" frame ")[1].split()[0].split("/")))
              for line in path.with_suffix(".fps.txt").read_text().splitlines()]
    return dict(run=path.stem, keys=keys, parsed_bytes=expected, **metrics,
                first_ms=round(first, 3), subsequent_max_ms=round(max(intervals, default=0), 3),
                worst_window_frame_p95_ms=max(row[2] for row in frames),
                max_frame_ms=max(row[3] for row in frames))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", nargs="+", type=Path)
    for run in parser.parse_args().runs:
        print(json.dumps(verify(run)))
