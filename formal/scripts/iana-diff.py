#!/usr/bin/env python3
"""Compares the IANA special-purpose address registries with `formal/Ssrf/Spec/Registry.lean`.

The model's rows come from the oracle's `registry` operation, so build the oracle first.
Exit codes: 0 equal, 1 different (the report is on stdout), 2 the comparison failed.
"""

from __future__ import annotations

import csv
import io
import ipaddress
import json
import re
import subprocess
import sys
import urllib.request
from pathlib import Path

ORACLE = Path(__file__).resolve().parents[1] / ".lake" / "build" / "bin" / "oracle"
URL = "https://www.iana.org/assignments/iana-ipv{v}-special-registry/iana-ipv{v}-special-registry-1.csv"
# A footnote such as ` [1]` may follow any cell.
FOOTNOTE = re.compile(r"\s*\[\d+\]")
REACH = {"True": "yes", "False": "no", "N/A": "na", "": "na"}
Rows = set[tuple[str, str]]


def cell(row: dict[str, str], column: str) -> str:
    return FOOTNOTE.sub("", row[column]).strip()


def parse_registry(text: str) -> Rows:
    """`(network, reach)` pairs; one address block cell may name two prefixes."""
    rows: Rows = set()
    for row in csv.DictReader(io.StringIO(text)):
        reach = REACH[cell(row, "Globally Reachable")]
        for block in cell(row, "Address Block").split(","):
            rows.add((str(ipaddress.ip_network(block.strip())), reach))
    return rows


def model_rows() -> dict[int, Rows]:
    reply = subprocess.run(
        [ORACLE], input='{"op":"registry"}\n', capture_output=True, text=True, check=True
    ).stdout
    registry = json.loads(reply)["ok"]
    return {
        4: {
            (str(ipaddress.IPv4Network((row["prefix"], row["len"]))), row["reach"])
            for row in registry["v4"]
        },
        6: {
            (str(ipaddress.IPv6Network((int(row["prefix"], 16), row["len"]))), row["reach"])
            for row in registry["v6"]
        },
    }


def fetch(version: int) -> str:
    with urllib.request.urlopen(URL.format(v=version), timeout=60) as response:
        return response.read().decode("utf-8")


def main() -> int:
    report = []
    for version, model in model_rows().items():
        iana = parse_registry(fetch(version))
        if not iana:
            raise ValueError(f"the IPv{version} registry has no rows")
        report += [f"- only in IANA: `{net}` reachable={reach}" for net, reach in sorted(iana - model)]
        report += [f"- only in the model: `{net}` reachable={reach}" for net, reach in sorted(model - iana)]
    print("\n".join(report))
    return 1 if report else 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Exception as error:  # any failure must not read as a difference
        print(f"iana-diff: {error}", file=sys.stderr)
        sys.exit(2)
