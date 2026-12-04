"""What every scenario shares, set by `run.py` (or by hand): the server address, the output folder, the browser."""

import os
import sys
import tempfile

sys.stdout.reconfigure(encoding="utf-8", errors="replace")  # Windows consoles default to cp1252

BASE = os.environ.get("BASE", "http://127.0.0.1:8099").rstrip("/")
OUT = os.environ.get("E2E_OUT") or os.path.join(tempfile.gettempdir(), "kura-e2e", "out")
os.makedirs(OUT, exist_ok=True)
STORAGE = os.environ.get("E2E_STORAGE", "")  # the server's STORAGE_DIR, for the scenarios that check files
HEADLESS = os.environ.get("HEADLESS", "1") != "0"


def chromium(p, **kw):
    """Chrome by default; BROWSER=msedge, or chromium for Playwright's own (CI)."""
    channel = os.environ.get("BROWSER", "chrome")
    return p.chromium.launch(channel=None if channel == "chromium" else channel, headless=HEADLESS, **kw)
