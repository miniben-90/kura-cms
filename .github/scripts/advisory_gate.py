"""CI gate for Rust security advisories (docs/DEPLOY.md, "Dependency audit").

Reads the JSON output of `cargo deny --format json check advisories` (one JSON object per line, on stderr),
prints every advisory as a GitHub warning and **fails only** for a vulnerability whose CVSS base score is >= 9.0
(critical). Advisories without a CVSS vector (unmaintained crates, most "unsound" notices) only warn.

Usage: python advisory_gate.py deny.json [--threshold 9.0]
Needs the `cvss` package (pip install cvss), which scores CVSS 3.x and 4.0 vectors.
"""

import argparse
import json
import sys

from cvss import CVSS3, CVSS4


def score(vector: str | None) -> float | None:
    if not vector:
        return None
    try:
        if vector.startswith("CVSS:4.0/"):
            return float(CVSS4(vector).base_score)
        if vector.startswith("CVSS:3."):
            return float(CVSS3(vector).scores()[0])
    except Exception as e:  # malformed vector: report it, do not hide the advisory
        print(f"::warning::unreadable CVSS vector {vector!r}: {e}")
    return None


def advisories(path: str):
    with open(path, encoding="utf-8") as f:
        for line in f:
            line = line.strip()
            if not line.startswith("{"):
                continue
            item = json.loads(line)
            if item.get("type") != "diagnostic":
                continue
            fields = item.get("fields", {})
            advisory = fields.get("advisory")
            if advisory:
                yield fields.get("code", "advisory"), advisory


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("report")
    parser.add_argument("--threshold", type=float, default=9.0)
    args = parser.parse_args()

    critical = []
    count = 0
    for code, adv in advisories(args.report):
        count += 1
        value = score(adv.get("cvss"))
        label = f"{adv.get('id')} ({code}) {adv.get('package')}: {adv.get('title')}"
        shown = "no CVSS score" if value is None else f"CVSS {value:.1f}"
        if code == "vulnerability" and value is not None and value >= args.threshold:
            critical.append(label)
            print(f"::error::{label} [{shown}] https://rustsec.org/advisories/{adv.get('id')}")
        else:
            print(f"::warning::{label} [{shown}] https://rustsec.org/advisories/{adv.get('id')}")

    print(f"{count} advisory(ies), {len(critical)} at or above CVSS {args.threshold}.")
    return 1 if critical else 0


if __name__ == "__main__":
    sys.exit(main())
