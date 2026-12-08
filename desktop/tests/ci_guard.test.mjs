// tools/perf/ci_guard.sh, CI's startup guard: a stand-in ost-desktop that
// logs its timings and then exits with a given status. A crash or hang on
// the way out fails the guard even though the timings were logged, and so
// does a quit that didn't close the web views (no line in its log).
// `node --test desktop/tests/`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, writeFileSync, chmodSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const guard = join(dirname(fileURLToPath(import.meta.url)), "../../tools/perf/ci_guard.sh");

function run(exit, { quitLog = true } = {}) {
    const w = mkdtempSync(join(tmpdir(), "ost-guard-"));
    try {
        const bin = join(w, "ost-desktop");
        // Its log file (in the guard's fresh XDG_STATE_HOME) has the quit's
        // web teardown line unless `quitLog` is false.
        const log = quitLog ? `mkdir -p "$XDG_STATE_HOME/ost"\necho "INFO ost_desktop: quit: web views and profiles closed views=0 profiles=1 left=0" > "$XDG_STATE_HOME/ost/ost-desktop.log"\n` : "";
        writeFileSync(bin, `#!/bin/sh\necho "PERF qml_ready 1200 ms"\necho "PERF first_frame 1500 ms"\n${log}exit ${exit}\n`);
        chmodSync(bin, 0o755);
        const r = spawnSync("sh", [guard, bin], { encoding: "utf8", env: { PATH: process.env.PATH } });
        return { status: r.status, out: r.stdout + r.stderr };
    } finally {
        rmSync(w, { recursive: true, force: true });
    }
}

test("a clean exit after the timings passes", () => {
    const r = run(0);
    assert.equal(r.status, 0, r.out);
    assert.match(r.out, /median first_frame: 1500 ms/);
});

test("a crash on the way out fails", () => {
    const r = run(139);
    assert.equal(r.status, 1, r.out);
    assert.match(r.out, /exited 139/);
});

test("a hang on the way out (timeout's 124) fails", () => {
    const r = run(124);
    assert.equal(r.status, 1, r.out);
    assert.match(r.out, /exited 124/);
});

test("a quit that didn't close the web views fails", () => {
    const r = run(0, { quitLog: false });
    assert.equal(r.status, 1, r.out);
    assert.match(r.out, /quit: web views and profiles closed/);
});
