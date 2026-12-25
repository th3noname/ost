#!/bin/sh
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
# Runs a ci.yml job's steps on a box, as CI runs them (2026-12-23: #899 failed on GitHub at
# steps no box run had included). The steps come out of ci.yml itself, so this can't drift from CI.
#
#   sh tools/ci/app-steps.sh [--job <id>] [--only <steps>] [--from <step>] [--setup]
#                            [--changes-base <ref>] [--set <output>=true|false]... [--list] [--lint]
#   sh tools/ci/app-steps.sh --list-jobs [--changes-base <ref>]
#
# Run it from the top of the tree. --job is a job's id in ci.yml; the default, build-test ("Build
# and test"), runs its steps from "Build ost-desktop and teams-cli" to "Compiler cache statistics"
# right here, with the job's build dependencies installed already (the box images have them).
# Another job runs its steps after its set-up the same way. A job whose container image isn't this
# machine's own system (deb-ubuntu-2610: ubuntu:26.10) runs whole, set-up included, in that image
# with podman or docker, the tree mounted at /w and its target/ in a volume of its own
# (ost-app-steps-<job>-target); with neither, it says the job was skipped and exits 3.
#
# <step> is a number from --list or a part of a step's name; --only takes several, comma-separated.
# Each step prints "=== START [n] <name>" and "=== RC=<rc> [n] <name> (<s> s)"; a failed step
# doesn't stop the run, and the end lists every failure (exit 1 if any).
#
# Like CI: the workflow's and the job's env (TEST_FEATURES and the rest; ${{ github.workspace }}
# and ${{ runner.temp }} filled in, any other GitHub expression left out), a fresh RUNNER_TEMP
# with GITHUB_STEP_SUMMARY, GITHUB_OUTPUT, GITHUB_ENV and GITHUB_PATH in it (what a step writes to
# GITHUB_ENV or GITHUB_PATH reaches the later steps), each step's timeout-minutes, and its shell:
# bash -e when ci.yml names none, as GitHub does. GITHUB_ACTIONS stays unset: the tree's scripts
# take it to mean a GitHub runner (apt mirrors). Steps that use an action aren't run.
#
# Changed files: a job or step that runs only "if: needs.changes.outputs.<x> == 'true'" runs when
# the changes job's pattern for <x> (its grep -E over the changed files) matches a file changed
# since --changes-base (git diff against its merge base; the working tree's edits count), or as
# --set <x>=... says. <x> = code is always true. Without a base or git, such a step runs anyway
# (and says so). --list-jobs lists every job, where it would run, and which of its steps depend on
# changed files, and with a base which of them those files switch on.
#
# --setup starts build-test earlier, at "Install build dependencies" (apt as root, and the compiler
# cache in /ccache and /etc/ccache.conf): only for a fresh CI container (agent-build.yml's
# app-steps kind), never on a box. With --setup, those steps and the build run whatever --only and
# --from say.
#
# --lint checks only that every step of the job (build-test's from "Install build dependencies"
# on) is one this can run: a run: step without other GitHub expressions, an action it may skip,
# if: only !cancelled(), always() or a changes output; and, for build-test, that both ends of its
# range are there. CI's Lint job runs it through tools/ci/test_app_steps.sh.
APPSTEPS_SELF=$0; export APPSTEPS_SELF
if [ -n "${APPSTEPS_IN_CONTAINER:-}" ] && ! command -v python3 > /dev/null; then
  echo "app-steps: installing python3 in the container" >&2
  # Through CI's apt wrapper (a time limit per try, three tries, a report of what hung): next to
  # this script in tools/ci, or, for a job in an image of its own, in .app-steps-apt/ beside the
  # copy of this script the container runs (both copied in from beside the script that started it).
  wrapper=$(dirname "$0")/apt-install.sh
  [ -f "$wrapper" ] || wrapper=$(dirname "$0")/.app-steps-apt/apt-install.sh
  [ -f "$wrapper" ] || { echo "app-steps: no apt-install.sh beside $0 to install python3 with; copy tools/ci/apt-install.sh and apt-prefetch.sh in with this script" >&2; exit 2; }
  sh "$wrapper" install -y -q --no-install-recommends python3 >&2 ||
    { echo "app-steps: couldn't install python3 in the container" >&2; exit 2; }
fi
exec python3 -I - "$@" <<'PY'
import os, re, sys, shutil, signal, subprocess, tempfile, time

DEFAULT_JOB = "build-test"
SETUP_FIRST = "Install build dependencies"
FIRST = "Build ost-desktop and teams-cli"
LAST = "Compiler cache statistics"
SETUP_NAMES = {"Install build dependencies", "Compiler cache"}
SETUP_IDS = {"ccache-key"}
STEP_KEYS = {"name", "run", "id", "if", "timeout-minutes", "env", "shell", "working-directory", "continue-on-error"}
RUN_IFS = {"${{ !cancelled() }}", "!cancelled()", "${{ always() }}", "always()", "success()", "${{ success() }}"}
SKIP_USES = ("actions/upload-artifact@", "actions/checkout@", "Swatinem/rust-cache@", "actions/cache/restore@", "actions/cache/save@")
COND = re.compile(r"^(?:\$\{\{\s*)?needs\.changes\.outputs\.([A-Za-z0-9_-]+)\s*==\s*'true'\s*(?:\}\})?$")
KNOWN_EXPR = re.compile(r"\$\{\{\s*(github\.workspace|runner\.temp)\s*\}\}")


def die(msg, code=2):
    print(f"app-steps: {msg}", file=sys.stderr)
    sys.exit(code)


def indent(line):
    return len(line) - len(line.lstrip(" "))


def scalar(v):
    v = v.strip()
    if len(v) >= 2 and v[0] == v[-1] and v[0] in "'\"":
        return v[1:-1]
    return re.sub(r"\s+#.*$", "", v)


def block(lines, i, ind):
    """Lines after i more indented than ind (blank lines included) -> (dedented text, next i)."""
    out = []
    i += 1
    while i < len(lines) and (not lines[i].strip() or indent(lines[i]) > ind):
        out.append(lines[i])
        i += 1
    while out and not out[-1].strip():
        out.pop()
    body = [l for l in out if l.strip()]
    cut = min((indent(l) for l in body), default=0)
    return "\n".join(l[cut:] for l in out) + "\n", i


def env_map(lines, i, ind):
    """A mapping of scalars under lines[i] ("env:"), its keys at the next indent."""
    env = {}
    j = i + 1
    while j < len(lines) and (not lines[j].strip() or lines[j].lstrip().startswith("#") or indent(lines[j]) > ind):
        m = re.match(r"^\s+([A-Za-z_][A-Za-z0-9_]*):\s*(.*)$", lines[j])
        if m and lines[j].strip() and not lines[j].lstrip().startswith("#") and indent(lines[j]) == ind + 2:
            env[m.group(1)] = scalar(m.group(2))
        j += 1
    return env


def read(path):
    try:
        return open(path, encoding="utf-8").read().split("\n")
    except OSError as e:
        die(f"can't read {path}: {e}")


def workflow_env(lines):
    for i, l in enumerate(lines):
        if l.rstrip() == "env:":
            return env_map(lines, i, 0)
    return {}


def job_ids(lines):
    try:
        k = next(i for i, l in enumerate(lines) if l.rstrip() == "jobs:")
    except StopIteration:
        return []
    return [m.group(1) for l in lines[k + 1:] if (m := re.match(r"^  ([A-Za-z0-9_-]+):\s*$", l))]


def parse_job(lines, job):
    start = next((i for i, l in enumerate(lines) if l.rstrip() == f"  {job}:"), None)
    if start is None:
        return None
    end = next((i for i in range(start + 1, len(lines)) if re.match(r"^  [^ #]", lines[i])), len(lines))
    jl = lines[start:end]
    info = {"id": job, "env": {}, "steps": [], "line": start + 1}
    k = None
    for i, l in enumerate(jl):
        m = re.match(r"^    ([A-Za-z-]+):\s*(.*)$", l)
        if not m:
            continue
        key, val = m.group(1), m.group(2).strip()
        if key == "env" and not val:
            info["env"] = env_map(jl, i, 4)
        elif key == "steps":
            k = i + 1
        elif key == "container":
            if val:
                info["container"] = scalar(val)
            else:
                img = next((scalar(x.split(":", 1)[1]) for x in jl[i + 1:i + 6] if re.match(r"^      image:", x)), None)
                if img:
                    info["container"] = img
        elif key in ("name", "if", "runs-on", "uses"):
            info[key] = scalar(val)
    if k is None:
        return info
    i = k
    while i < len(jl):
        l = jl[i]
        if not l.startswith("      - "):
            i += 1
            continue
        step, keys = {"line": start + i + 1}, []
        jl[i] = "        " + l[8:]  # the item's first key, at its keys' indent
        while i < len(jl):
            l = jl[i]
            if l.startswith("      - ") and keys or (l.strip() and not l.lstrip().startswith("#") and indent(l) < 8):
                break
            m = re.match(r"^        ([A-Za-z-]+):\s*(.*)$", l)
            if not m:
                i += 1
                continue
            key, val = m.group(1), m.group(2).strip()
            keys.append(key)
            if key == "run" and val in ("|", "|-", "|+", ">", ">-"):
                step["folded"] = val.startswith(">")
                step["run"], i = block(jl, i, 8)
                continue
            if key == "env" and not val:
                step["env"] = env_map(jl, i, 8)
                _, i = block(jl, i, 8)
                continue
            if not val:  # with: and other nested maps
                _, i = block(jl, i, 8)
                continue
            step[key] = scalar(val) if key != "run" else val + "\n"
            i += 1
        step["keys"] = keys
        info["steps"].append(step)
    return info


def parse(path):
    """build-test's workflow env, job env and steps (the tests compare this with PyYAML)."""
    lines = read(path)
    job = parse_job(lines, DEFAULT_JOB) or die(f"{path} has no {DEFAULT_JOB} job")
    return workflow_env(lines), job["env"], job["steps"]


def label(s):
    if s.get("name"):
        return s["name"]
    first = next((l.strip() for l in s.get("run", "").split("\n") if l.strip()), "")
    return f"({s.get('id') or 'unnamed'}) {first}"


def is_setup(s):
    return s.get("name") in SETUP_NAMES or s.get("id") in SETUP_IDS


def select(job, setup):
    """The steps to consider: build-test's range (from SETUP_FIRST with setup), or the whole job."""
    steps = job["steps"]
    if job["id"] != DEFAULT_JOB:
        for s in steps:
            s["setup"] = is_setup(s)
        return steps
    names = [s.get("name") for s in steps]
    first = SETUP_FIRST if setup else FIRST
    if first not in names or FIRST not in names or LAST not in names:
        return None
    a, f, b = names.index(first), names.index(FIRST), names.index(LAST)
    if not a <= f <= b:
        return None
    for s in steps[a:f]:
        s["setup"] = True
    return steps[a:b + 1]


def changes_patterns(lines):
    """The changes job's outputs that come from a grep -E over the changed files: {output: regex}."""
    job = parse_job(lines, "changes")
    pats = {}
    for s in (job or {}).get("steps", []):
        m = re.search(r"grep -qE '([^']+)'", s.get("run", ""))
        if s.get("id") and m:
            pats[s["id"]] = m.group(1)
    return pats


def changed_files(base):
    try:
        mb = subprocess.run(["git", "merge-base", base, "HEAD"], capture_output=True, text=True, check=True).stdout.strip()
        out = subprocess.run(["git", "diff", "--no-renames", "--name-only", mb], capture_output=True, text=True, check=True).stdout
    except (OSError, subprocess.CalledProcessError) as e:
        die(f"can't list the files changed since {base}: {getattr(e, 'stderr', '') or e}")
    return [f for f in out.split("\n") if f]


def cond_of(expr):
    """None for a step that always runs here, the changes output's name, or False (can't run)."""
    if expr is None or expr in RUN_IFS:
        return None
    m = COND.match(expr.strip())
    return m.group(1) if m else False


def problems(wf_env, job, rng):
    out = []
    if rng is None:
        return [f'the {job["id"]} job has no step "{SETUP_FIRST}" then "{FIRST}" followed by "{LAST}"']
    expr_env = {k for k, v in {**wf_env, **job["env"]}.items() if "${{" in KNOWN_EXPR.sub("", v)}
    if cond_of(job.get("if")) is False:
        out.append(f"job {job['id']}: if: {job['if']} (only a changes output runs here)")
    for s in rng:
        what = f'line {s["line"]} ({s.get("name") or s.get("uses") or "a step"})'
        if "uses" in s:
            if not s["uses"].startswith(SKIP_USES):
                out.append(f"{what}: uses an action ({s['uses']}), which this can't run")
            continue
        if "run" not in s:
            out.append(f"{what}: neither run: nor uses:")
            continue
        for key in s["keys"]:
            if key not in STEP_KEYS:
                out.append(f"{what}: a key this doesn't know: {key}")
        if s.get("folded"):
            out.append(f"{what}: a folded (>) run: block")
        if "${{" in KNOWN_EXPR.sub("", s["run"]):
            out.append(f"{what}: a GitHub expression in run:")
        if cond_of(s.get("if")) is False:
            out.append(f"{what}: if: {s['if']} (only !cancelled(), always() or a changes output run here)")
        if s.get("shell", "bash") not in ("bash", "sh"):
            out.append(f"{what}: shell: {s['shell']}")
        for k, v in s.get("env", {}).items():
            if "${{" in KNOWN_EXPR.sub("", v):
                out.append(f"{what}: env {k} is a GitHub expression")
        for k in expr_env:
            if re.search(r"\$\{?" + re.escape(k) + r"\b", s["run"]):
                out.append(f"{what}: uses ${k}, which ci.yml sets from a GitHub expression")
    return out


def host_image():
    if os.environ.get("APPSTEPS_HOST"):  # (app-steps-box.sh: the box's system, listing on the laptop)
        return os.environ["APPSTEPS_HOST"]
    try:
        kv = dict(l.split("=", 1) for l in open("/etc/os-release").read().split("\n") if "=" in l)
        return f"{kv.get('ID', '').strip(chr(34))}:{kv.get('VERSION_ID', '').strip(chr(34))}"
    except OSError:
        return ""


def norm_image(img):
    return re.sub(r"^(docker\.io/)?(library/)?", "", img or "")


def where(job, host):
    img = norm_image(job.get("container"))
    if job.get("uses"):
        return "a reusable workflow: not run here"
    if not (job.get("runs-on") or "").startswith("ubuntu"):
        return f"runs on {job.get('runs-on')}: not run here"
    if not img:
        return "GitHub's runner itself: here, on this box"
    if img == host:
        return f"{img}: here (this box is {host})"
    return f"{img}: in that container (podman or docker)"


def main(argv):
    only = frm = base = None
    ci = ".github/workflows/ci.yml"
    mode, setup, job_id, in_container = "run", False, DEFAULT_JOB, bool(os.environ.get("APPSTEPS_IN_CONTAINER"))
    sets, passthrough = {}, []
    it = iter(argv)
    for a in it:
        if a in ("--only", "--from", "--ci-yml", "--job", "--changes-base", "--set"):
            v = next(it, None) or die(f"{a} needs a value")
            if a == "--only":
                only = v
            elif a == "--from":
                frm = v
            elif a == "--ci-yml":
                ci = v
            elif a == "--job":
                job_id = v
            elif a == "--changes-base":
                base = v
            else:
                k, _, val = v.partition("=")
                val in ("true", "false") or die(f"--set {v}: <output>=true or false")
                sets[k] = val == "true"
            if a in ("--only", "--from", "--set"):
                passthrough += [a, v]
        elif a in ("--list", "--lint", "--list-jobs", "--print-sets"):
            mode = a[2:]
        elif a == "--setup":
            setup = True
        elif a in ("-h", "--help"):
            print("usage: app-steps.sh [--job <id>] [--only <steps>] [--from <step>] [--setup] [--changes-base <ref>] [--set <x>=true|false] [--list] [--lint] | --list-jobs")
            return 0
        else:
            die(f"unknown argument {a}")
    lines = read(ci)
    wf_env = workflow_env(lines)
    pats = changes_patterns(lines)
    outputs = {"code": True}
    changed = None
    if base:
        changed = changed_files(base)
        for k, p in pats.items():
            outputs[k] = any(re.search(p, f) for f in changed)
    outputs.update(sets)
    host = host_image()

    def state(name):
        if name is None:
            return "runs"
        if name in outputs:
            return f"changes.{name}: {'ON' if outputs[name] else 'off'}"
        return f"changes.{name}: unknown (no --changes-base)"

    if mode == "print-sets":  # (app-steps-box.sh: the changes outputs for a box, which has no .git)
        print(" ".join(f"--set {k}={'true' if v else 'false'}" for k, v in outputs.items() if k != "code"))
        return 0
    if mode == "list-jobs":
        print(f"jobs in {ci}" + (f"; {len(changed)} file(s) changed since {base}" if base else "; no --changes-base, so conditions aren't evaluated"))
        for j in job_ids(lines):
            job = parse_job(lines, j)
            c = cond_of(job.get("if"))
            jc = "" if c is None else f"; if {job['if']}" if c is False else f"; {state(c)}"
            print(f"  {j:24} {job.get('name', j)[:40]:40} {where(job, host)}{jc}")
            for s in job["steps"]:
                sc = cond_of(s.get("if"))
                if isinstance(sc, str) and sc != "code":
                    print(f"      step \"{label(s)}\": {state(sc)}")
        if base:
            for k, p in pats.items():
                hits = [f for f in changed if re.search(p, f)]
                print(f"  changes.{k}: {'ON' if hits else 'off'}" + (f" ({', '.join(hits[:5])}{', ...' if len(hits) > 5 else ''})" if hits else ""))
        return 0

    job = parse_job(lines, job_id) or die(f"{ci} has no job {job_id} (see --list-jobs)")
    img = norm_image(job.get("container"))
    container = bool(img) and img != host and not in_container
    whole = in_container or setup or container or mode == "lint"
    rng = select(job, whole)
    bad = problems(wf_env, job, rng)
    if mode == "lint":
        for p in bad:
            print(f"app-steps: {ci}: {p}")
        print(f"app-steps: {job_id}: {len(rng or [])} steps, {len(bad)} problem(s)")
        return 1 if bad else 0
    if bad:
        for p in bad:
            print(f"app-steps: {ci}: {p}", file=sys.stderr)
        die("ci.yml has steps this can't run (above)")
    jc = cond_of(job.get("if"))
    if isinstance(jc, str) and outputs.get(jc) is False:
        print(f"app-steps: job {job_id} wouldn't run on CI: its if: {job['if']} is false for these changes")
        return 0
    if container and mode == "run":
        return run_container(job_id, img, base and {k: v for k, v in outputs.items() if k != "code"} or sets, passthrough)
    runnable = [s for s in rng if "run" in s and (whole or not s.get("setup"))]
    for s in runnable:
        s["label"] = label(s)
    numbered = list(enumerate(runnable, 1))

    def pick(spec):
        hits = []
        for part in spec.split(","):
            part = part.strip()
            if not part:
                continue
            got = [n for n, s in numbered if (part.isdigit() and int(part) == n) or (not part.isdigit() and part.lower() in s["label"].lower())]
            if not got:
                die(f'no step matches "{part}" (see --list)')
            hits += got
        return hits

    chosen = [n for n, _ in numbered]
    if frm:
        f = pick(frm)
        chosen = [n for n in chosen if n >= min(f)]
    if only:
        o = set(pick(only))
        chosen = [n for n in chosen if n in o]
    if whole:
        chosen = sorted(set(chosen) | {n for n, s in numbered if s.get("setup") or s.get("name") == FIRST})
    if mode == "list":
        if container:
            print(f"job {job_id} runs in {img} (this machine is {host or 'unknown'}): with podman or docker, set-up included")
        for n, s in numbered:
            t = f" (timeout {s['timeout-minutes']} min)" if "timeout-minutes" in s else ""
            c = cond_of(s.get("if"))
            c = f" [{state(c)}]" if isinstance(c, str) else ""
            print(f"{n:2} {s['label']}{t}{c}{'' if n in chosen else '  [not chosen]'}")
        for s in rng:
            if "run" not in s:
                print(f" - not run here: {s.get('uses')}")
            elif not whole and s.get("setup"):
                print(f" - not run here (set-up; --setup or a container runs it): {label(s)}")
        return 0
    if not os.path.isfile("Cargo.toml"):
        die("run it from the top of the tree (no Cargo.toml here)")
    temp = tempfile.mkdtemp(prefix="app-steps-")
    files = {k: os.path.join(temp, f) for k, f in (("GITHUB_STEP_SUMMARY", "step_summary.md"), ("GITHUB_OUTPUT", "output"), ("GITHUB_ENV", "env"), ("GITHUB_PATH", "path"))}
    for f in files.values():
        open(f, "w").close()
    expr = {"github.workspace": os.getcwd(), "runner.temp": temp}

    def fill(v):
        return KNOWN_EXPR.sub(lambda m: expr[m.group(1)], v)

    env = dict(os.environ)
    for k in ("GITHUB_ACTIONS", "APPSTEPS_IN_CONTAINER", "APPSTEPS_SELF"):
        env.pop(k, None)
    for k, v in {**wf_env, **job["env"]}.items():
        v = fill(v)
        if "${{" not in v:
            env[k] = v
    env.update(RUNNER_TEMP=temp, GITHUB_WORKSPACE=os.getcwd(), **files)
    print(f"app-steps: {job_id}: {len(chosen)} of {len(numbered)} steps from {ci}{' (in ' + img + ')' if in_container else ''}; RUNNER_TEMP={temp}", flush=True)
    failed, skipped = [], []
    for n, s in numbered:
        if n not in chosen:
            continue
        c = cond_of(s.get("if"))
        if isinstance(c, str) and c != "code":
            if outputs.get(c) is False:
                print(f"=== SKIP [{n}] {s['label']} (if: {s['if']}: off for these changes)", flush=True)
                skipped.append(n)
                continue
            if c not in outputs:
                print(f"=== NOTE [{n}] {s['label']}: if: {s['if']} can't be told here (no --changes-base); running it", flush=True)
        step_env = dict(env)
        step_env.update({k: fill(v) for k, v in s.get("env", {}).items()})
        script = os.path.join(temp, f"step-{n}.sh")
        with open(script, "w") as fh:
            fh.write(fill(s["run"]))
        cmd = ["sh", "-e", script] if s.get("shell") == "sh" else (
            ["bash", "--noprofile", "--norc", "-eo", "pipefail", script] if s.get("shell") == "bash" else ["bash", "-e", script])
        limit = float(s["timeout-minutes"]) * 60 if "timeout-minutes" in s else None
        print(f"=== START [{n}] {s['label']}", flush=True)
        t0 = time.time()
        p = subprocess.Popen(cmd, env=step_env, stdin=subprocess.DEVNULL, cwd=s.get("working-directory") or None, start_new_session=True)
        try:
            rc = p.wait(timeout=limit)
        except subprocess.TimeoutExpired:
            os.killpg(p.pid, signal.SIGTERM)
            try:
                p.wait(timeout=15)
            except subprocess.TimeoutExpired:
                os.killpg(p.pid, signal.SIGKILL)
                p.wait()
            rc = f"timeout ({s['timeout-minutes']} min)"
        except KeyboardInterrupt:
            os.killpg(p.pid, signal.SIGTERM)
            p.wait()
            print(f"=== INTERRUPTED [{n}] {s['label']}", flush=True)
            return 130
        print(f"=== RC={rc} [{n}] {s['label']} ({time.time() - t0:.0f} s)", flush=True)
        if rc != 0 and s.get("continue-on-error") != "true":
            failed.append((n, s["label"], rc))
        # What the step left in GITHUB_ENV and GITHUB_PATH reaches the steps after it, as on GitHub.
        lines_ = open(files["GITHUB_ENV"]).read().split("\n")
        j = 0
        while j < len(lines_):
            m = re.match(r"^([A-Za-z_][A-Za-z0-9_]*)<<(.+)$", lines_[j])
            if m:
                k, mark, val, j = m.group(1), m.group(2), [], j + 1
                while j < len(lines_) and lines_[j] != mark:
                    val.append(lines_[j])
                    j += 1
                env[k] = "\n".join(val)
            elif "=" in lines_[j]:
                k, v = lines_[j].split("=", 1)
                env[k] = v
            j += 1
        for d in reversed([x for x in open(files["GITHUB_PATH"]).read().split("\n") if x.strip()]):
            env["PATH"] = d + os.pathsep + env["PATH"]
        open(files["GITHUB_PATH"], "w").close()
    print(f"app-steps: {job_id}: {len(chosen) - len(skipped)} run, {len(failed)} failed{f', {len(skipped)} skipped (off for these changes)' if skipped else ''}; RUNNER_TEMP={temp}")
    for n, name, rc in failed:
        print(f"app-steps: FAILED [{n}] {name} (rc {rc})")
    return 1 if failed else 0


def run_container(job_id, img, outputs, passthrough):
    eng = next((e for e in ("podman", "docker") if shutil.which(e)), None)
    if not eng:
        print(f"app-steps: SKIPPED job {job_id}: it runs in {img}, and this machine has neither podman nor docker")
        return 3
    self_ = os.environ.get("APPSTEPS_SELF", "")
    if not os.path.isfile(self_):
        die(f"can't find this script ({self_!r}) to run it in the container")
    inner = ".app-steps-container.sh"
    shutil.copyfile(self_, inner)
    # The apt wrapper beside this script goes in with it, for an image without python3 (the tree
    # may be older than the wrapper; see the top of this file).
    apt_dir, apt_files = ".app-steps-apt", ("apt-install.sh", "apt-prefetch.sh")
    here = os.path.dirname(self_)
    if all(os.path.isfile(os.path.join(here, f)) for f in apt_files):
        os.makedirs(apt_dir, exist_ok=True)
        for f in apt_files:
            shutil.copyfile(os.path.join(here, f), os.path.join(apt_dir, f))
    args = ["--job", job_id] + passthrough
    for k, v in outputs.items():
        if f"{k}=" not in " ".join(passthrough):
            args += ["--set", f"{k}={'true' if v else 'false'}"]
    # docker runs as root: what the job writes in the tree goes back to its owner (not the target
    # volume). Rootless podman's root is already the user.
    own = f"find /w -xdev -uid 0 -exec chown {os.getuid()}:{os.getgid()} {{}} + 2>/dev/null; " if eng == "docker" else ""
    # Rootless podman over ssh (macbook's VM, 2026-12-23): its default systemd cgroup manager asks
    # the user's systemd over D-Bus, which refuses ("requires interactive authentication").
    glob = ["--cgroup-manager=cgroupfs"] if eng == "podman" else []
    cmd = [eng] + glob + ["run", "--rm", "-v", f"{os.getcwd()}:/w", "-w", "/w", "-v", f"ost-app-steps-{job_id}-target:/w/target",
           "-e", "APPSTEPS_IN_CONTAINER=1", img, "sh", "-c", f'sh /w/{inner} "$@"; rc=$?; {own}exit $rc', "sh"] + args
    print(f"app-steps: job {job_id} runs in {img} with {eng}: {' '.join(args)}", flush=True)
    try:
        return subprocess.run(cmd, stdin=subprocess.DEVNULL).returncode
    finally:
        for f in apt_files:
            try:
                os.remove(os.path.join(apt_dir, f))
            except OSError:
                pass
        try:
            os.rmdir(apt_dir)
        except OSError:
            pass
        try:
            os.remove(inner)
        except OSError:
            pass


sys.exit(main(sys.argv[1:]))
PY
