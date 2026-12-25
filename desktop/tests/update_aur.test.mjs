// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// desktop/packaging/update-aur.sh: --check builds and checks the AUR
// packages without the AUR (no key read, no ssh, no clone, no push), and
// nothing reaches `git push` without the key (TASK-0282). pacman, su, git,
// makepkg and the rest are stand-ins on PATH that log what they're asked;
// AUR_HOME stands in for /home/builder. `node --test desktop/tests/`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, mkdirSync, writeFileSync, readFileSync, existsSync, rmSync, chmodSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const script = join(dirname(fileURLToPath(import.meta.url)), "../packaging/update-aur.sh");
const SUM = "a".repeat(64);

function stub(bin, name, body) {
    writeFileSync(join(bin, name), "#!/bin/sh\n" + body + "\n");
    chmodSync(join(bin, name), 0o755);
}

// Runs update-aur.sh with `args` and `env` in a fresh work folder; returns
// the result and the log of the commands the stand-ins were asked to run.
function run(args, env = {}, { sum = SUM } = {}) {
    const w = mkdtempSync(join(tmpdir(), "ost-aur-"));
    try {
        const bin = join(w, "bin"), home = join(w, "home"), log = join(w, "log");
        mkdirSync(bin);
        mkdirSync(home);
        writeFileSync(log, "");
        const say = `echo "$(basename "$0") $*" >> '${log}'`;
        for (const n of ["pacman", "useradd", "chown", "chmod", "namcap"]) stub(bin, n, say);
        stub(bin, "id", say + "\nexit 0");
        // install -d [-m M] [-o U] <dir>
        stub(bin, "install", say + '\nfor a; do d=$a; done\nmkdir -p "$d"');
        // su builder -c <command>
        stub(bin, "su", say + '\nexec sh -c "$3"');
        stub(bin, "updpkgsums", say);
        // makepkg --printsrcinfo: one release file, with the sum the release lists.
        stub(bin, "makepkg", say + `\nprintf 'pkgbase = ost-bin\\n\\tsource = ost-1.2.3-x86_64.AppImage::https://example.invalid/a\\n\\tsha256sums = ${sum}\\n'`);
        // git: clone makes the folder; "diff --cached --quiet" says there are changes.
        stub(bin, "git", say + '\ncase "$1" in clone) for a; do d=$a; done; mkdir -p "$d" ;; diff) exit 1 ;; esac\nexit 0');
        const sums = join(w, "SHA256SUMS");
        writeFileSync(sums, `${SUM}  ost-1.2.3-x86_64.AppImage\n`);
        const r = spawnSync("sh", [script, ...args], {
            encoding: "utf8",
            env: { PATH: bin + ":/usr/bin:/bin", SHA256SUMS: sums, AUR_HOME: home, ...env },
        });
        return { ...r, log: readFileSync(log, "utf8"), ssh: existsSync(join(home, ".ssh")) };
    } finally {
        rmSync(w, { recursive: true, force: true });
    }
}

test("without the key and without --check, nothing runs", () => {
    const r = run(["1.2.3"]);
    assert.notEqual(r.status, 0);
    assert.match(r.stderr, /the AUR push key \(or --check/);
    assert.equal(r.log, "");
});

test("--check without the key builds and checks every package and pushes nothing", () => {
    const r = run(["--check", "1.2.3"]);
    assert.equal(r.status, 0, r.stdout + r.stderr);
    assert.match(r.stdout, /ost-bin 1\.2\.3: built and checked/);
    assert.match(r.stdout, /ost 1\.2\.3: built and checked/);
    assert.match(r.stdout, /nothing was pushed to the AUR/);
    assert.match(r.log, /updpkgsums/);
    assert.match(r.log, /namcap PKGBUILD/);
    assert.doesNotMatch(r.log, /^git /m, "no git at all: no clone, no commit, no push");
    assert.equal(r.ssh, false, "no ~/.ssh is made");
});

test("--check with a key set still reads no key and pushes nothing", () => {
    const r = run(["--check", "1.2.3"], { AUR_SSH_KEY: "not a real key" });
    assert.equal(r.status, 0, r.stdout + r.stderr);
    assert.doesNotMatch(r.log, /^git /m);
    assert.equal(r.ssh, false);
});

test("--check still holds the sums to the release's SHA256SUMS", () => {
    const r = run(["--check", "1.2.3"], {}, { sum: "b".repeat(64) });
    assert.notEqual(r.status, 0);
    assert.match(r.stderr, /but the release's SHA256SUMS has a{64}/);
    assert.doesNotMatch(r.stdout, /nothing was pushed/);
});

test("with the key, it clones and pushes as before", () => {
    const r = run(["1.2.3"], { AUR_SSH_KEY: "not a real key" });
    assert.equal(r.status, 0, r.stdout + r.stderr);
    assert.match(r.log, /^git clone -q ssh:\/\/aur@aur\.archlinux\.org\/ost-bin\.git /m);
    assert.match(r.log, /push -q origin HEAD:master/);
    assert.match(r.stdout, /ost-bin 1\.2\.3 pushed/);
    assert.equal(r.ssh, true);
});
