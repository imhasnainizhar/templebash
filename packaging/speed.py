#!/usr/bin/env python3
"""Times templebash on the machine it runs on and prints the numbers.

  speed.py <templebash binary>

NF-scope-04: from starting the program to the first frame that shows the shell's
output, which is its first prompt. templebash marks that frame by creating the
empty file named by TEMPLEBASH_READY_FILE; a build that does not fails here.

NF-scope-05, Linux only (needs an X server and xdotool): while `cat` prints a
100 MB text file, press Enter and time how long the shell takes to get it.
How smoothly the window draws meanwhile is not measured.

The shell's startup file, in a throwaway home folder, also writes empty files:
when it reaches its prompt, and for each line it reads during the flood.
"""

import os
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

RUNS = 5
PROMPT_LIMIT = 2.0 if sys.platform == "win32" else 1.0
INPUT_LIMIT = 0.1
FLOOD_BYTES = 100_000_000
# A login shell reads the first of these; templebash starts one on macOS and Windows.
STARTUP_FILE = {"linux": ".bashrc", "darwin": ".zshrc", "win32": ".bash_profile"}

PROMPT_HOOK = {
    "linux": "PROMPT_COMMAND=': >\"$TB_MARK\"'\n",
    "darwin": 'precmd() { : >"$TB_MARK" }\n',
    "win32": "PROMPT_COMMAND=': >\"$TB_MARK\"'\n",
}

# The flood runs behind a `read`, so each Enter can be answered during it.
FLOOD_HOOK = """\
{ cat "$TB_FLOOD"; : >"$TB_MARK.done"; } &
: >"$TB_MARK"
n=0
while IFS= read -r line; do n=$((n + 1)); : >"$TB_MARK.$n"; done
"""


def wait_for(path, app, seconds, home, why=lambda: ""):
    end = time.monotonic() + seconds
    while not path.exists():
        if app.poll() is not None or time.monotonic() > end:
            logs = "".join(p.read_text(errors="replace") for p in home.rglob("templebash.log"))
            state = "exited" if app.poll() is not None else "is still running"
            sys.exit(f"speed: no {path.name}; templebash {state} (limit {seconds} s)\n{why()}{logs}")
        time.sleep(0.002)


def start(binary, home, startup, **extra):
    """Starts templebash with `home` as the user's folder and `startup` as the shell's file."""
    (home / STARTUP_FILE[sys.platform]).write_text(startup, newline="\n")
    env = dict(os.environ, HOME=str(home), **extra)
    env["TB_MARK"] = (home / "mark").as_posix()
    if sys.platform == "win32":
        env.update(USERPROFILE=str(home), APPDATA=str(home))
    else:
        env.pop("ZDOTDIR", None)
        env["XDG_CONFIG_HOME"] = str(home / ".config")
        env["SHELL"] = "/bin/zsh" if sys.platform == "darwin" else "/bin/bash"
    for old in [*home.glob("mark*"), *home.glob("ready")]:
        old.unlink()
    return subprocess.Popen([binary], env=env, cwd=home)


def stop(app):
    app.kill()
    app.wait()


def not_ready(home):
    if not (home / "mark").exists():
        return "The shell did not reach its prompt.\n"
    return (
        "The shell reached its prompt, but templebash did not create the file named by "
        "TEMPLEBASH_READY_FILE: this build does not support it, or it drew no frame "
        "with the shell's output.\n"
    )


def first_prompt(binary, home):
    ready = home / "ready"
    times = []
    for _ in range(RUNS):
        began = time.monotonic()
        app = start(binary, home, PROMPT_HOOK[sys.platform], TEMPLEBASH_READY_FILE=str(ready))
        try:
            wait_for(ready, app, 30, home, lambda: not_ready(home))
            times.append(time.monotonic() - began)
        finally:
            stop(app)
    median = statistics.median(times)
    each = " ".join(f"{t:.3f}" for t in times)
    report(f"NF-scope-04 first prompt on screen: median {median:.3f} s, limit {PROMPT_LIMIT:.0f} s (runs: {each})")
    return median <= PROMPT_LIMIT


def input_during_flood(binary, home):
    flood = home / "flood.txt"
    line = b"the quick brown fox jumps over the lazy dog 0123456789 abcdefghij klmnopqrst\n"
    flood.write_bytes(line * (FLOOD_BYTES // len(line) + 1))
    app = start(binary, home, FLOOD_HOOK, TB_FLOOD=str(flood))
    times = []
    try:
        wait_for(home / "mark", app, 30, home)
        began = time.monotonic()
        xdotool = ["xdotool", "search", "--sync", "--onlyvisible", "--name", "templebash"]
        subprocess.run(xdotool + ["windowfocus", "--sync"], check=True, timeout=30)
        while not (home / "mark.done").exists():
            if time.monotonic() - began > 300:
                sys.exit("speed: cat was not done after 300 s")
            pressed = time.monotonic()
            subprocess.run(["xdotool", "key", "Return"], check=True, timeout=30)
            wait_for(home / f"mark.{len(times) + 1}", app, 30, home)
            times.append(time.monotonic() - pressed)
            time.sleep(0.05)
        took = time.monotonic() - began
    finally:
        stop(app)
    if not times:
        sys.exit("speed: cat ended before a key could be pressed")
    report(
        f"NF-scope-05 input during cat of 100 MB: worst {max(times) * 1000:.0f} ms, "
        f"median {statistics.median(times) * 1000:.0f} ms, limit {INPUT_LIMIT * 1000:.0f} ms "
        f"({len(times)} keys, cat took {took:.1f} s)"
    )
    return max(times) <= INPUT_LIMIT


def report(text):
    print(text, flush=True)
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a", encoding="utf-8") as out:
            out.write(text + "\n")


def main():
    binary = str(Path(sys.argv[1]).resolve())
    home = Path(tempfile.mkdtemp(prefix="tb speed "))
    try:
        # Without it, Ubuntu prints a sudo hint before the first prompt.
        (home / ".hushlogin").touch()
        ok = first_prompt(binary, home)
        if sys.platform == "linux":
            ok = input_during_flood(binary, home) and ok
        else:
            report("NF-scope-05: not measured here (no way to type into the window unattended)")
    finally:
        # A shell that has not ended yet may still hold the folder on Windows.
        shutil.rmtree(home, ignore_errors=True)
    if not ok:
        sys.exit("speed: over the limit")


if __name__ == "__main__":
    main()
