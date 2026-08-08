#!/usr/bin/env python3
"""Run a command on Windows and record wall time plus peak working set."""

from __future__ import annotations

import argparse
import ctypes
import json
import subprocess
import time
from ctypes import wintypes
from pathlib import Path


class ProcessMemoryCounters(ctypes.Structure):
    _fields_ = [
        ("cb", wintypes.DWORD),
        ("PageFaultCount", wintypes.DWORD),
        ("PeakWorkingSetSize", ctypes.c_size_t),
        ("WorkingSetSize", ctypes.c_size_t),
        ("QuotaPeakPagedPoolUsage", ctypes.c_size_t),
        ("QuotaPagedPoolUsage", ctypes.c_size_t),
        ("QuotaPeakNonPagedPoolUsage", ctypes.c_size_t),
        ("QuotaNonPagedPoolUsage", ctypes.c_size_t),
        ("PagefileUsage", ctypes.c_size_t),
        ("PeakPagefileUsage", ctypes.c_size_t),
    ]


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--label", required=True)
    parser.add_argument("--stdout", type=Path, required=True)
    parser.add_argument("--stderr", type=Path, required=True)
    parser.add_argument("--evidence", type=Path, required=True)
    parser.add_argument("command", nargs=argparse.REMAINDER)
    value = parser.parse_args()
    if value.command and value.command[0] == "--":
        value.command = value.command[1:]
    if not value.command:
        parser.error("a command is required after --")
    return value


def main() -> None:
    args = parse_args()
    for path in (args.stdout, args.stderr, args.evidence):
        path.parent.mkdir(parents=True, exist_ok=True)
    started = time.perf_counter()
    peak = 0
    creation_flags = getattr(subprocess, "CREATE_NO_WINDOW", 0)
    with args.stdout.open("wb") as stdout, args.stderr.open("wb") as stderr:
        process = subprocess.Popen(args.command, stdout=stdout, stderr=stderr, creationflags=creation_flags)
        get_memory = ctypes.windll.psapi.GetProcessMemoryInfo
        counters = ProcessMemoryCounters()
        counters.cb = ctypes.sizeof(counters)
        while process.poll() is None:
            if get_memory(int(process._handle), ctypes.byref(counters), counters.cb):
                peak = max(peak, int(counters.PeakWorkingSetSize))
            time.sleep(0.1)
        exit_code = process.wait()
    elapsed = time.perf_counter() - started
    evidence = {
        "schemaVersion": 1,
        "label": args.label,
        "command": [Path(args.command[0]).name, *args.command[1:]],
        "exitCode": exit_code,
        "wallTimeSeconds": round(elapsed, 3),
        "peakWorkingSetBytes": peak,
    }
    args.evidence.write_text(json.dumps(evidence, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(evidence, ensure_ascii=False))
    raise SystemExit(exit_code)


if __name__ == "__main__":
    main()
