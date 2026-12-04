"""Runs the end-to-end scenarios, each against a throwaway server of its own (SQLite, temporary storage, free port).

Self-contained and portable (Windows, Linux, CI): no PostgreSQL snapshot nor fixed path. For each data set a scenario needs,
a server is seeded once (the "sample" set by `seed.py` through the API, with real images; the "dev" sets by the server's
`seed` command); its database and storage are then copied for every scenario, so each one starts from the same state.

    python e2e/run.py                      # every scenario
    python e2e/run.py trash texts          # some of them (file name without `scenario_` and `.py`; `main` = scenario.py)
    python e2e/run.py --list               # the scenarios, their data set and browser

Needs: the built administration (`yarn build`, `SOLID_DEV=1` to list Solid diagnostics) and the server binary (`cargo build`;
`--server` or `KURA_SERVER` if it is not `server/target/debug/kura-cms-server`), the packages of `requirements.txt`, Chrome
or Playwright's Chromium (`BROWSER=chromium`) and, for the Selenium scenarios, Firefox (geckodriver is found by Selenium).
Every server log and screenshot ends up in `--out` (default: `<temp>/kura-e2e`).
"""

import argparse
import os
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path

sys.stdout.reconfigure(encoding="utf-8", errors="replace")
E2E = Path(__file__).resolve().parent
ROOT = E2E.parent.parent
EXE = ".exe" if os.name == "nt" else ""

# Scenario -> (data set, browser). "sample": seed.py (French titles, real images, moi@exemple.fr);
# "dev": `seed` (admin@example.com, rows without image files); "dev120": `seed --photos 120` (paging, an album to reorder).
SCENARIOS = {
    "main": ("sample", "firefox"),
    "collections": ("sample", "firefox"),
    "settings": ("sample", "firefox"),
    "site": ("sample", "firefox"),
    "dnd": ("sample", "firefox"),
    "trash": ("sample", "chrome"),
    "texts": ("sample", "chrome"),
    "cover": ("sample", "chrome"),
    "site_icon": ("dev", "chrome"),
    "site_logo": ("sample", "chrome"),
    "theme_install": ("sample", "chrome"),
    "translations": ("dev", "chrome"),
    "photo_view": ("dev", "chrome"),
    "smoke": ("dev120", "chrome"),
}
SAMPLE_ACCOUNT = ("moi@exemple.fr", "mon-mot-de-passe-long")


def script(name: str) -> Path:
    return E2E / ("scenario.py" if name == "main" else f"scenario_{name}.py")


def free_port() -> int:
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def sqlite_url(db: Path) -> str:
    return "sqlite://" + db.as_posix() + "?mode=rwc"


class Server:
    """A server process on a database file and a storage folder of a work directory."""

    def __init__(self, binary: Path, work: Path, themes: Path | None = None):
        self.binary, self.work, self.port = binary, work, free_port()
        self.base = f"http://127.0.0.1:{self.port}"
        self.env = {
            **os.environ,
            "DATABASE_URL": sqlite_url(work / "kura.db"),
            "STORAGE_DIR": str(work / "storage"),
            "PORT": str(self.port),
            "PUBLIC_URL": self.base,
            "ADMIN_DIR": str(ROOT / "backoffice" / "dist"),
            # In the work directory, never in the repository (themes get installed there): a fixture, or the bundled
            # themes copied in at startup, as the Docker image does.
            "THEMES_DIR": str(themes or work / "themes"),
            **({} if themes else {"BUNDLED_THEMES_DIR": str(ROOT / "server" / "themes")}),
            "RUST_LOG": os.environ.get("RUST_LOG", "warn"),
        }
        self.proc: subprocess.Popen | None = None

    def command(self, *args: str) -> None:
        r = subprocess.run([str(self.binary), *args], env=self.env, cwd=ROOT / "server", capture_output=True, text=True)
        if r.returncode != 0:
            raise RuntimeError(f"{' '.join(args)} failed:\n{r.stdout}\n{r.stderr}")

    def start(self) -> None:
        self.log = open(self.work / "server.log", "w", encoding="utf-8")
        self.proc = subprocess.Popen([str(self.binary)], env=self.env, cwd=ROOT / "server", stdout=self.log, stderr=subprocess.STDOUT)
        for _ in range(60):
            try:
                urllib.request.urlopen(self.base + "/api/health", timeout=2)
                return
            except OSError:
                if self.proc.poll() is not None:
                    break
                time.sleep(0.5)
        self.stop()
        raise RuntimeError("the server did not start:\n" + (self.work / "server.log").read_text(encoding="utf-8")[-3000:])

    def stop(self) -> None:
        if self.proc and self.proc.poll() is None:
            self.proc.terminate()
            try:
                self.proc.wait(10)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait()
        if self.proc:
            self.log.close()
        self.proc = None


def themes_fixture(dest: Path) -> Path:
    """Themes folder of scenario_site.py: `admin` (the server's own pages) and `default`, a child theme with its own 404 (`sombre`), a child theme with a color
    setting (`couleur`), an incompatible theme (`futur`, api_version 2) and a theme whose template does not compile (`syntaxe`)."""
    if dest.exists():
        shutil.rmtree(dest)
    for bundled in ("admin", "default"):
        shutil.copytree(ROOT / "server" / "themes" / bundled, dest / bundled)
    files = {
        "sombre/theme.toml": 'name = "sombre"\nversion = "0.2.0"\nauthor = "Moi"\ndescription = "Variante sombre du thème par défaut."\n'
        'api_version = 1\nparent = "default"\n',
        "sombre/templates/404.html": "{% extends 'base.html' %}{% block content %}<p>Perdu dans la nuit</p>{% endblock %}\n",
        "futur/theme.toml": 'name = "futur"\nversion = "9.0.0"\napi_version = 2\n',
        "syntaxe/theme.toml": 'name = "syntaxe"\nversion = "1.0.0"\napi_version = 1\nparent = "default"\n',
        "syntaxe/templates/casse.html": "{% if %}pas du jinja\n",
        "couleur/theme.toml": 'name = "couleur"\nversion = "0.1.0"\napi_version = 1\nparent = "default"\n',
        "couleur/settings.schema.json": '{ "fields": [ { "key": "accent_color", "type": "color", "label": "Accent color", "default": "#2f4fd8" } ] }\n',
    }
    for rel, text in files.items():
        (dest / rel).parent.mkdir(parents=True, exist_ok=True)
        (dest / rel).write_text(text, encoding="utf-8", newline="\n")
    return dest


def seed(kind: str, binary: Path, out: Path) -> Path:
    """Seeds a data set once; returns its work directory (database + storage), copied for each scenario."""
    work = out / f"seed-{kind}"
    if work.exists():
        shutil.rmtree(work)
    work.mkdir(parents=True)
    server = Server(binary, work)
    if kind == "sample":
        server.command("create-admin", "--email", SAMPLE_ACCOUNT[0], "--password", SAMPLE_ACCOUNT[1])
        server.start()
        try:
            r = subprocess.run([sys.executable, str(E2E / "seed.py")], env={**server.env, "BASE": server.base}, capture_output=True, text=True)
            if r.returncode != 0:
                raise RuntimeError("seed.py failed:\n" + r.stdout + r.stderr)
        finally:
            server.stop()
    else:
        server.command("seed", *(["--photos", "120"] if kind == "dev120" else []))
    (work / "server.log").unlink(missing_ok=True)
    return work


def run(name: str, binary: Path, seeds: dict[str, Path], out: Path, timeout: int) -> tuple[bool, str]:
    kind, browser = SCENARIOS[name]
    work = out / name
    if work.exists():
        shutil.rmtree(work)
    shutil.copytree(seeds[kind], work)
    themes = themes_fixture(work / "themes") if name == "site" else None
    server = Server(binary, work, themes)
    server.start()
    shots = work / "shots"
    shots.mkdir()
    env = {
        **server.env,
        "BASE": server.base,
        "E2E_OUT": str(shots),
        "E2E_STORAGE": str(work / "storage"),
        "E2E_THEMES": str(themes or ""),
        "E2E_THEMES_DIR": server.env["THEMES_DIR"],
        "PYTHONIOENCODING": "utf-8",
    }
    started = time.time()
    try:
        r = subprocess.run([sys.executable, str(script(name))], env=env, capture_output=True, text=True, encoding="utf-8",
                           errors="replace", timeout=timeout, cwd=E2E)
        output, code = r.stdout + r.stderr, r.returncode
    except subprocess.TimeoutExpired as e:
        output, code = (e.stdout or "") + (e.stderr or "") + f"\n(timeout after {timeout} s)", -1
        output = output if isinstance(output, str) else output.decode("utf-8", "replace")
    finally:
        server.stop()
    (work / "output.txt").write_text(output, encoding="utf-8")
    m = re.findall(r"(\d+)/(\d+) checks passed", output)
    passed = code == 0 and bool(m) and m[-1][0] == m[-1][1]
    failures = [l for l in output.splitlines() if l.lstrip().startswith(("✗", "FAIL"))]
    tail = "\n".join(failures[:15]) if failures else "\n".join(output.splitlines()[-15:])
    summary = f"{m[-1][0]}/{m[-1][1]}" if m else "no summary"
    return passed, f"{name}: {summary} ({browser}, {time.time() - started:.0f} s)" + ("" if passed else "\n" + tail)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("names", nargs="*", help="scenarios to run (default: all)")
    ap.add_argument("--server", default=os.environ.get("KURA_SERVER"), help="server binary")
    ap.add_argument("--out", default=os.environ.get("E2E_DIR", str(Path(tempfile.gettempdir()) / "kura-e2e")))
    ap.add_argument("--timeout", type=int, default=600, help="per scenario, in seconds")
    ap.add_argument("--list", action="store_true")
    a = ap.parse_args()
    if a.list:
        for n, (kind, browser) in SCENARIOS.items():
            print(f"{n:14} {kind:7} {browser:8} {script(n).name}")
        return 0
    names = a.names or list(SCENARIOS)
    unknown = [n for n in names if n not in SCENARIOS]
    if unknown:
        print("unknown scenario(s):", ", ".join(unknown), "(see --list)")
        return 2
    binary = Path(a.server) if a.server else ROOT / "server" / "target" / "debug" / f"kura-cms-server{EXE}"
    if not binary.exists():
        print(f"server binary not found: {binary} (cargo build, or --server)")
        return 2
    if not (ROOT / "backoffice" / "dist" / "index.html").exists():
        print("administration not built: yarn build (SOLID_DEV=1 for diagnostics)")
        return 2
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    seeds = {}
    for kind in dict.fromkeys(SCENARIOS[n][0] for n in names):
        t = time.time()
        seeds[kind] = seed(kind, binary, out)
        print(f"data set {kind}: seeded in {time.time() - t:.0f} s", flush=True)
    ok = 0
    for n in names:
        try:
            passed, line = run(n, binary, seeds, out, a.timeout)
        except Exception as e:  # a server that does not start fails this scenario, not the run
            passed, line = False, f"{n}: {e}"
        ok += passed
        print(("PASS " if passed else "FAIL ") + line, flush=True)
    print(f"\n{ok}/{len(names)} scenarios passed (logs and screenshots: {out})")
    return 0 if ok == len(names) else 1


if __name__ == "__main__":
    sys.exit(main())
