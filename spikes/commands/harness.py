#!/usr/bin/env python3
"""Throwaway proof: how closely does a bundled shell + command set match
real Ubuntu bash + GNU tools?  Standard library only.

  harness.py gen  --cases DIR --out DIR
      Run on Ubuntu with the system bash and GNU tools. Writes the expected
      stdout, exit code and the external tools each case used.

  harness.py run  --candidate NAME --shell PATH --path DIR... --allow PREFIX...
                  --expected DIR --cases DIR --out DIR
      Run every case with the candidate shell on a PATH made only of the
      candidate's own directories and compare with the expected output.

A case that does not match is a result, not an error. A broken harness (no
expected data, a tool resolving outside the candidate, a flaky case on Ubuntu,
an unusable shell) exits non-zero.
"""
import argparse
import json
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path

TIMEOUT = 30

# Every external tool a case may use. The Ubuntu run puts a logging shim for
# each of these first on PATH, so a case's tool needs are measured, not guessed.
UNIVERSE = """
ls cp mv rm mkdir rmdir ln readlink chmod touch stat cat head tail sort uniq cut
tr wc nl paste comm tee seq yes expr basename dirname realpath mktemp find xargs
grep sed awk tar gzip date env printenv sleep true false echo printf diff od bash sh
""".split()

# Shown for information only: which of these exist outside the candidate.
OS_PROBE = ["awk", "tar", "gzip", "diff", "bash", "sed", "grep", "find"]


class HarnessError(Exception):
    pass


def case_files(cases_dir):
    files = sorted(Path(cases_dir).resolve().glob("*.sh"))
    if not files:
        raise HarnessError(f"no cases in {cases_dir}")
    return files


def base_env(path_value, home):
    env = dict(os.environ)
    for k in list(env):
        if k.upper() in ("PATH", "LANG", "LANGUAGE", "TZ", "BASH_ENV", "ENV", "CDPATH", "SHELLOPTS", "BASHOPTS", "IFS") or k.startswith("LC_"):
            del env[k]
    env["PATH"] = path_value
    env["LC_ALL"] = "C.UTF-8"
    env["LANG"] = "C.UTF-8"
    env["TZ"] = "UTC"
    env["HOME"] = home
    return env


def run_one(argv, cwd, env, timeout=TIMEOUT):
    """Run argv, capture stdout/stderr through files (no pipe left open by a
    stray background job). Returns (code or None on timeout, stdout, stderr)."""
    out_f = Path(cwd).parent / "stdout.bin"
    err_f = Path(cwd).parent / "stderr.bin"
    with open(out_f, "wb") as fo, open(err_f, "wb") as fe:
        kw = {}
        if os.name != "nt":
            kw["start_new_session"] = True
        p = subprocess.Popen(argv, cwd=cwd, env=env, stdin=subprocess.DEVNULL, stdout=fo, stderr=fe, **kw)
        code = None
        try:
            code = p.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            if os.name == "nt":
                subprocess.run(["taskkill", "/T", "/F", "/PID", str(p.pid)], capture_output=True)
            else:
                try:
                    os.killpg(p.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
            p.wait()
    return code, out_f.read_bytes(), err_f.read_bytes()


def run_case(shell, case, path_value, scratch_root):
    root = Path(tempfile.mkdtemp(prefix="case-", dir=scratch_root))
    work = root / "work"
    home = root / "home"
    work.mkdir()
    home.mkdir()
    code, out, err = run_one([shell, str(case)], work, base_env(path_value, str(home)))
    shutil.rmtree(root, ignore_errors=True)
    return code, out, err


# ---------------------------------------------------------------- gen
def cmd_gen(a):
    cases = case_files(a.cases)
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    scratch = Path(tempfile.mkdtemp(prefix="gen-"))
    shims = scratch / "shims"
    shims.mkdir()
    log = scratch / "shim.log"
    sys_path = os.environ["PATH"]
    for tool in UNIVERSE:
        real = shutil.which(tool, path=sys_path)
        if real is None:
            raise HarnessError(f"ubuntu is missing {tool}")
        s = shims / tool
        s.write_text(f'#!/bin/bash\necho {tool} >> "$SHIM_LOG"\nexec -a {tool} {real} "$@"\n')
        s.chmod(0o755)
    shell = shutil.which("bash", path=sys_path)
    meta = {"bash": subprocess.run([shell, "--version"], capture_output=True, text=True).stdout.splitlines()[0]}
    for t in ("ls", "grep", "sed", "find", "awk", "tar", "sort"):
        r = subprocess.run([shutil.which(t, path=sys_path), "--version"], capture_output=True, text=True)
        meta[t] = (r.stdout or r.stderr).splitlines()[0]
    meta["os"] = Path("/etc/os-release").read_text().split("PRETTY_NAME=")[1].splitlines()[0].strip('"')
    (out / "meta.json").write_text(json.dumps(meta, indent=1))
    os.environ["SHIM_LOG"] = str(log)
    for case in cases:
        runs = []
        for _ in range(2):
            log.write_text("")
            code, o, e = run_case(shell, case, str(shims), scratch)
            runs.append((code, o, e, sorted(set(log.read_text().split()))))
        if runs[0][:2] != runs[1][:2]:
            raise HarnessError(f"{case.name}: Ubuntu output is not deterministic")
        code, o, e, used = runs[0]
        if code is None:
            raise HarnessError(f"{case.name}: timed out on Ubuntu")
        if b"command not found" in e:
            raise HarnessError(f"{case.name}: uses a tool outside the universe: {e[:200]!r}")
        stem = case.stem
        (out / f"{stem}.out").write_bytes(o)
        (out / f"{stem}.code").write_text(str(code))
        (out / f"{stem}.needs").write_text(" ".join(used))
        (out / f"{stem}.err").write_bytes(e)
    print(f"generated {len(cases)} expected results with {meta['bash']}")


# ---------------------------------------------------------------- shims
def cmd_shims(a):
    """Make one name per uutils applet pointing at the multicall binary."""
    exe = Path(a.coreutils).resolve()
    names = subprocess.run([str(exe), "--list"], capture_output=True, text=True, check=True).stdout.split()
    if len(names) < 50:
        raise HarnessError(f"coreutils --list returned only {len(names)} applets")
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    ext = exe.suffix
    for n in names:
        if n.startswith("[") and os.name == "nt":
            continue
        dst = out / (n + ext)
        if dst.exists() or dst.is_symlink():
            dst.unlink()
        if os.name == "nt":
            try:
                os.link(exe, dst)
            except OSError:
                shutil.copy2(exe, dst)
        else:
            dst.symlink_to(exe)
    print(f"made {len(names)} applet names in {out}")


# ---------------------------------------------------------------- size / table
def tree_bytes(p):
    p = Path(p)
    if p.is_symlink() or p.is_file():
        return p.lstat().st_size
    return sum(tree_bytes(c) for c in p.iterdir()) if p.is_dir() else 0


def cmd_size(a):
    """Bytes on disk (apparent size, symlinks not followed) of each path."""
    total = 0
    for p in a.paths:
        n = tree_bytes(p)
        total += n
        print(f"{n:>12,d} B  {n / 1048576:8.1f} MiB  {p}")
    print(f"{total:>12,d} B  {total / 1048576:8.1f} MiB  TOTAL")


def cmd_table(a):
    rows = []
    for f in sorted(Path(a.dir).rglob("results.json")):
        s = json.loads(f.read_text())["summary"]
        rows.append(s)
    print(f"{'candidate':28s} {'pass':>5s} {'differ':>6s} {'missing':>7s} {'total':>5s} {'crlf-only':>9s}")
    for s in rows:
        print(f"{s['candidate']:28s} {s['pass']:5d} {s['differ']:6d} {s['missing']:7d} {s['total']:5d} {s['pass_needing_crlf_normalisation']:9d}")
    if not rows:
        raise HarnessError(f"no results under {a.dir}")


# ---------------------------------------------------------------- run
def norm_path(p):
    p = p.strip().replace("\\", "/")
    if len(p) > 2 and p[0] == "/" and p[2] == "/" and p[1].isalpha():  # /c/foo -> c:/foo
        p = p[1] + ":" + p[2:]
    return p.lower().rstrip("/")


def resolve_tools(shell, path_value, scratch):
    """Ask the candidate shell itself where each tool lives."""
    script = scratch / "resolve.sh"
    script.write_text(
        "for t in " + " ".join(UNIVERSE) + "; do\n"
        '  p=$(type -P "$t" 2>/dev/null) || p=""\n'
        '  printf "%s\\t%s\\n" "$t" "$p"\n'
        "done\n",
        newline="\n",
    )
    work = scratch / "rwork"
    work.mkdir(exist_ok=True)
    code, out, err = run_one([shell, str(script)], work, base_env(path_value, str(scratch)))
    if code != 0:
        raise HarnessError(f"candidate shell could not resolve tools (rc={code}): {err[:300]!r}")
    res = {}
    for line in out.decode("utf-8", "replace").splitlines():
        t, _, p = line.partition("\t")
        res[t] = p.strip().replace("\r", "")
    return res


def tool_version(shell, tool, path_value, scratch):
    script = scratch / "ver.sh"
    script.write_text(f"{tool} --version 2>&1 | head -n 1\n", newline="\n")
    work = scratch / "rwork"
    code, out, err = run_one([shell, str(script)], work, base_env(path_value, str(scratch)), timeout=20)
    return out.decode("utf-8", "replace").strip().splitlines()[0] if out.strip() else "(no --version output)"


def first_diff(exp, act):
    el = exp.decode("utf-8", "replace").splitlines()
    al = act.decode("utf-8", "replace").splitlines()
    for i in range(max(len(el), len(al))):
        e = el[i] if i < len(el) else "<none>"
        a = al[i] if i < len(al) else "<none>"
        if e != a:
            return i + 1, e, a
    return 0, "", ""


def short(s, n=44):
    s = ascii(s)[1:-1]
    return s if len(s) <= n else s[: n - 1] + "~"


def cmd_run(a):
    cases = case_files(a.cases)
    expected = Path(a.expected)
    if not (expected / "meta.json").exists():
        raise HarnessError(f"no expected data in {expected}")
    out_dir = Path(a.out)
    out_dir.mkdir(parents=True, exist_ok=True)
    shell = a.shell
    if not Path(shell).exists() and not shutil.which(shell):
        raise HarnessError(f"shell not found: {shell}")
    path_value = os.pathsep.join(a.path)
    allow = [norm_path(p) for p in a.allow]
    scratch = Path(tempfile.mkdtemp(prefix="run-"))
    meta = json.loads((expected / "meta.json").read_text())
    outside_os = {t: shutil.which(t) for t in OS_PROBE}

    resolved = resolve_tools(shell, path_value, scratch)
    bad = [(t, p) for t, p in resolved.items() if p and not any(norm_path(p).startswith(x) for x in allow)]
    if bad:
        raise HarnessError(f"tools resolved outside the candidate: {bad}")
    missing_tools = sorted(t for t, p in resolved.items() if not p)

    versions = {}
    (scratch / "rwork").mkdir(exist_ok=True)
    versions["shell"] = run_one([shell, "--version"], scratch / "rwork", base_env(path_value, str(scratch)))[1].decode("utf-8", "replace").splitlines()[:1]
    for t in ("ls", "grep", "sed", "find", "awk", "tar", "sort"):
        if resolved.get(t):
            versions[t] = tool_version(shell, t, path_value, scratch)

    results = []
    for case in cases:
        stem = case.stem
        exp_out = (expected / f"{stem}.out").read_bytes()
        exp_code = int((expected / f"{stem}.code").read_text())
        needs = (expected / f"{stem}.needs").read_text().split()
        miss = [t for t in needs if not resolved.get(t)]
        t0 = time.time()
        code, o, e = run_case(shell, case, path_value, scratch)
        dt = time.time() - t0
        crlf = False
        if code is not None and code == exp_code and o == exp_out:
            status = "pass"
        elif code is not None and code == exp_code and o.replace(b"\r\n", b"\n") == exp_out:
            status, crlf = "pass", True
        elif miss:
            status = "missing"
        else:
            status = "differ"
        rec = {"case": stem, "status": status, "crlf_only": crlf, "missing_tools": miss, "seconds": round(dt, 2)}
        if status != "pass":
            line, el, al = first_diff(exp_out, o)
            rec.update(
                exp_code=exp_code,
                act_code="timeout" if code is None else code,
                first_diff_line=line,
                exp_line=el[:300],
                act_line=al[:300],
                act_stderr=e.decode("utf-8", "replace")[:400],
            )
        results.append(rec)

    counts = {k: sum(1 for r in results if r["status"] == k) for k in ("pass", "differ", "missing")}
    summary = {
        "candidate": a.candidate,
        "total": len(results),
        **counts,
        "pass_needing_crlf_normalisation": sum(1 for r in results if r["crlf_only"]),
        "tools_missing": missing_tools,
        "resolved": resolved,
        "versions": versions,
        "reference": meta,
        "os_tools_not_used": outside_os,
        "path": path_value,
    }
    (out_dir / "results.json").write_text(json.dumps({"summary": summary, "cases": results}, indent=1))
    print_report(summary, results, out_dir)


def print_report(s, results, out_dir):
    lines = []
    w = lines.append
    w(f"## candidate {s['candidate']}: pass {s['pass']}  differ {s['differ']}  missing {s['missing']}  (of {s['total']}; "
      f"{s['pass_needing_crlf_normalisation']} passed only after CRLF->LF)")
    w(f"reference: {s['reference']['bash']} on {s['reference']['os']}")
    for k, v in s["versions"].items():
        w(f"version {k}: {v}")
    w("tool resolution (what the candidate shell found on its own PATH):")
    for t in UNIVERSE:
        w(f"  {t:9s} {s['resolved'].get(t) or 'MISSING'}")
    w("on the OS but NOT used by this candidate: " + ", ".join(f"{t}={p}" for t, p in s["os_tools_not_used"].items() if p))
    w("")
    w(f"{'case':34s} {'result':8s} {'rc e/a':8s} first difference (line: expected | actual)")
    for r in results:
        if r["status"] == "pass":
            continue
        if r["status"] == "missing":
            w(f"{r['case']:34s} {'MISSING':8s} {'-':8s} needs {','.join(r['missing_tools'])}")
        else:
            w(f"{r['case']:34s} {'DIFFER':8s} {str(r['exp_code'])+'/'+str(r['act_code']):8s} "
              f"{r['first_diff_line']}: {short(r['exp_line'])} | {short(r['act_line'])}")
    text = "\n".join(lines)
    print(text)
    (Path(out_dir) / "report.txt").write_text(text + "\n", encoding="utf-8")
    summ = os.environ.get("GITHUB_STEP_SUMMARY")
    if summ:
        with open(summ, "a", encoding="utf-8") as f:
            f.write(f"### {s['candidate']}\n\n| pass | differ | missing | total | CRLF-only passes |\n|---|---|---|---|---|\n"
                    f"| {s['pass']} | {s['differ']} | {s['missing']} | {s['total']} | {s['pass_needing_crlf_normalisation']} |\n\n")
            f.write("<details><summary>report</summary>\n\n```\n" + text + "\n```\n</details>\n\n")


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    g = sub.add_parser("gen")
    g.add_argument("--cases", required=True)
    g.add_argument("--out", required=True)
    r = sub.add_parser("run")
    r.add_argument("--candidate", required=True)
    r.add_argument("--shell", required=True)
    r.add_argument("--path", action="append", required=True)
    r.add_argument("--allow", action="append", required=True)
    r.add_argument("--expected", required=True)
    r.add_argument("--cases", required=True)
    r.add_argument("--out", required=True)
    m = sub.add_parser("shims")
    m.add_argument("--coreutils", required=True)
    m.add_argument("--out", required=True)
    z = sub.add_parser("size")
    z.add_argument("paths", nargs="+")
    t = sub.add_parser("table")
    t.add_argument("dir")
    a = ap.parse_args()
    try:
        if hasattr(sys.stdout, "reconfigure"):
            sys.stdout.reconfigure(encoding="utf-8")
        {"gen": cmd_gen, "run": cmd_run, "shims": cmd_shims, "size": cmd_size, "table": cmd_table}[a.cmd](a)
    except HarnessError as e:
        print(f"HARNESS ERROR: {e}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
