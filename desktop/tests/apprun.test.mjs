// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// The AppImage's AppRun (written by desktop/packaging/build-appimage.sh): its
// OpenSSL 3 fallback (TASK-0989). It lists usr/lib/openssl3/probe, linked
// against libssl.so.3 and libcrypto.so.3 only, with the system's loader; when
// that says one of the two is missing (Fedora 45 and Ubuntu 26.10 ship
// OpenSSL 4), OST's copy goes first on the library path, OpenSSL is pointed
// at the system's CA certificates when neither SSL_CERT_FILE nor SSL_CERT_DIR
// is set (at a bundle or folder that exists), and one line on stderr says so.
// Anything else (the system has OpenSSL 3, no loader, no probe) changes
// nothing, and OST is always started. The AppRun is taken from
// build-appimage.sh with the loader paths pointed at a stand-in that records
// what it lists and prints $LDOUT, and the certificate paths at test files.
// `node --test desktop/tests/`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, mkdirSync, writeFileSync, readFileSync, existsSync, rmSync, chmodSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const build = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "../packaging/build-appimage.sh"), "utf8");
const appRun = build.match(/^cat > AppDir\/AppRun <<'EOF'\n([\s\S]*?)^EOF$/m)[1];
const LOADERS = ["/lib64/ld-linux-x86-64.so.2", "/lib/x86_64-linux-gnu/ld-linux-x86-64.so.2"];
// The CA bundles AppRun looks for, in its order, and the folder after them.
const BUNDLES = ["/etc/pki/tls/certs/ca-bundle.crt", "/etc/ssl/certs/ca-certificates.crt", "/etc/ssl/ca-bundle.pem", "/etc/ssl/cert.pem"];
const CERTDIR = "/etc/ssl/certs";

test("the AppRun names the loaders and certificate paths this test replaces", () => {
    for (const p of [...LOADERS, ...BUNDLES]) assert.ok(appRun.includes(p), p);
    assert.ok(appRun.includes(`[ -d ${CERTDIR} ]`));
});

function setup({ loader = true, probe = true, bundles = [], certdir = false } = {}) {
    const w = mkdtempSync(join(tmpdir(), "ost-apprun-"));
    const exe = (p, body) => { writeFileSync(p, `#!/bin/sh\n${body}\n`); chmodSync(p, 0o755); };
    mkdirSync(join(w, "app/usr/bin"), { recursive: true });
    mkdirSync(join(w, "app/usr/lib/openssl3"), { recursive: true });
    mkdirSync(join(w, "path"));
    mkdirSync(join(w, "etc"));
    if (probe) writeFileSync(join(w, "app/usr/lib/openssl3/probe"), "");
    // The binaries record how they were started, with the environment AppRun
    // leaves them, and exit 7.
    for (const b of ["ost-desktop", "teams-cli"]) {
        exe(join(w, "app/usr/bin", b),
            `echo "${b} $* | LD=\${LD_LIBRARY_PATH-unset} | FILE=\${SSL_CERT_FILE-unset} | DIR=\${SSL_CERT_DIR-unset}" >> "$MARK"; exit 7`);
    }
    // The stand-in loader records what it lists and prints what a real one would.
    const ld = join(w, "ld");
    if (loader) exe(ld, 'echo "$*" >> "$LDMARK"; printf "%s\\n" "$LDOUT"; [ -n "$LDRC" ] && exit "$LDRC"; exit 0');
    for (const t of ["dirname", "readlink", "basename", "printf", "cat"]) {
        const r = spawnSync("sh", ["-c", `command -v ${t}`], { encoding: "utf8" }).stdout.trim();
        if (r.startsWith("/")) exe(join(w, "path", t), `exec ${r} "$@"`);
    }
    let script = appRun;
    for (const l of LOADERS) script = script.split(l).join(loader ? ld : join(w, "no-such-loader"));
    // Certificate paths: each bundle becomes etc/bundle<i> (created when listed
    // in `bundles`), the folder etc/certs (created when `certdir`).
    BUNDLES.forEach((b, i) => {
        script = script.split(b).join(join(w, "etc", `bundle${i}`));
        if (bundles.includes(i)) writeFileSync(join(w, "etc", `bundle${i}`), "certs");
    });
    script = script.split(`-d ${CERTDIR} ]`).join(`-d ${join(w, "etc/certs")} ]`).split(`SSL_CERT_DIR=${CERTDIR};`).join(`SSL_CERT_DIR=${join(w, "etc/certs")};`);
    if (certdir) mkdirSync(join(w, "etc/certs"));
    writeFileSync(join(w, "app/AppRun"), script);
    chmodSync(join(w, "app/AppRun"), 0o755);
    return w;
}

function run(w, { ldout = "", ldrc = "", args = [], argv0, env: extra = {} } = {}) {
    rmSync(join(w, "mark"), { force: true });
    rmSync(join(w, "ldmark"), { force: true });
    const env = { PATH: join(w, "path"), MARK: join(w, "mark"), LDMARK: join(w, "ldmark"), LDOUT: ldout, LDRC: ldrc, ...extra };
    if (argv0) env.ARGV0 = argv0;
    const r = spawnSync("/bin/sh", [join(w, "app/AppRun"), ...args], { encoding: "utf8", env });
    const read = (f) => (existsSync(join(w, f)) ? readFileSync(join(w, f), "utf8") : "");
    return { status: r.status, stderr: r.stderr, started: read("mark"), listed: read("ldmark") };
}

const MISSING = [
    "\tlibssl.so.3 => not found\n\tlibcrypto.so.3 => not found\n\tlibc.so.6 => /lib64/libc.so.6",
    "\tlibssl.so.3 => /usr/lib64/libssl.so.3\n\tlibcrypto.so.3 => not found",
    "ld-linux-x86-64.so.2: error while loading shared libraries: libssl.so.3: cannot open shared object file: No such file or directory",
    "ld-linux-x86-64.so.2: error while loading shared libraries: libcrypto.so.3: cannot open shared object file: No such file or directory",
];
const NOTE = "OST: using OST's own OpenSSL 3; install openssl3-libs (Fedora) or libssl3t64 (Ubuntu) to get your system's\n";

test("no OpenSSL 3 on the system: OST's copy first on the path, the system's CA bundle, one line, OST starts", (t) => {
    const w = setup({ bundles: [1, 3], certdir: true });
    t.after(() => rmSync(w, { recursive: true, force: true }));
    const own = join(w, "app/usr/lib/openssl3");
    for (const ldout of MISSING) {
        const r = run(w, { ldout, ldrc: ldout.includes("error") ? "127" : "", args: ["--check-web", "a b"] });
        assert.equal(r.listed, `--list ${own}/probe\n`, "the probe, not OST's binary");
        assert.equal(r.stderr, NOTE, ldout);
        // The first bundle that exists (the second of four here); no folder with it.
        assert.equal(r.started, `ost-desktop --check-web a b | LD=${own} | FILE=${join(w, "etc/bundle1")} | DIR=unset\n`, ldout);
        assert.equal(r.status, 7, "OST's own exit status");
    }
});

test("the library path the user had stays, after OST's copy; an empty one gains no empty entry", (t) => {
    const w = setup({ bundles: [0] });
    t.after(() => rmSync(w, { recursive: true, force: true }));
    const own = join(w, "app/usr/lib/openssl3");
    let r = run(w, { ldout: MISSING[0], env: { LD_LIBRARY_PATH: "/opt/x/lib:/opt/y" } });
    assert.match(r.started, new RegExp(`\\| LD=${own}:/opt/x/lib:/opt/y \\|`));
    r = run(w, { ldout: MISSING[0], env: { LD_LIBRARY_PATH: "" } });
    assert.match(r.started, new RegExp(`\\| LD=${own} \\|`));
});

test("certificates: only when neither variable is set, and only at a bundle or folder that exists", (t) => {
    const cases = [
        // [setup, the user's environment, the FILE and DIR OST gets]
        [{ bundles: [0, 1, 2, 3] }, {}, [/etc\/bundle0$/, "unset"]],
        [{ bundles: [2] }, {}, [/etc\/bundle2$/, "unset"]],
        [{ bundles: [], certdir: true }, {}, ["unset", /etc\/certs$/]],
        [{ bundles: [], certdir: false }, {}, ["unset", "unset"]],
        [{ bundles: [0], certdir: true }, { SSL_CERT_FILE: "/mine.pem" }, ["/mine.pem", "unset"]],
        [{ bundles: [0], certdir: true }, { SSL_CERT_DIR: "/mine" }, ["unset", "/mine"]],
        [{ bundles: [0], certdir: true }, { SSL_CERT_FILE: "/f.pem", SSL_CERT_DIR: "/d" }, ["/f.pem", "/d"]],
    ];
    for (const [opts, env, [file, dir]] of cases) {
        const w = setup(opts);
        t.after(() => rmSync(w, { recursive: true, force: true }));
        const r = run(w, { ldout: MISSING[0], env });
        const m = r.started.match(/FILE=(.*) \| DIR=(.*)$/m);
        assert.ok(m, r.started);
        const label = JSON.stringify([opts, env]);
        if (file instanceof RegExp) assert.match(m[1], file, label); else assert.equal(m[1], file, label);
        if (dir instanceof RegExp) assert.match(m[2], dir, label); else assert.equal(m[2], dir, label);
        assert.equal(r.stderr, NOTE);
    }
});

test("the system has OpenSSL 3, or the loader says something else: nothing changes, nothing said", (t) => {
    const w = setup({ bundles: [0], certdir: true });
    t.after(() => rmSync(w, { recursive: true, force: true }));
    for (const [ldout, ldrc] of [
        ["\tlibssl.so.3 => /lib64/libssl.so.3\n\tlibcrypto.so.3 => /lib64/libcrypto.so.3\n\tlibc.so.6 => /lib64/libc.so.6", ""],
        ["\tlibssl.so.4 => /lib64/libssl.so.4", ""],
        ["", "1"],
    ]) {
        const r = run(w, { ldout, ldrc, args: ["x"], env: { LD_LIBRARY_PATH: "/opt/z" } });
        assert.equal(r.stderr, "", ldout);
        assert.equal(r.started, "ost-desktop x | LD=/opt/z | FILE=unset | DIR=unset\n", ldout);
        assert.equal(r.status, 7);
    }
});

test("no loader at either place, or no probe in the AppImage: nothing changes, OST starts", (t) => {
    for (const opts of [{ loader: false }, { probe: false }]) {
        const w = setup({ ...opts, bundles: [0] });
        t.after(() => rmSync(w, { recursive: true, force: true }));
        const r = run(w, { ldout: MISSING[0], args: ["y"] });
        assert.equal(r.stderr, "", JSON.stringify(opts));
        assert.equal(r.listed, "", "the loader isn't asked");
        assert.equal(r.started, "ost-desktop y | LD=unset | FILE=unset | DIR=unset\n");
        assert.equal(r.status, 7);
    }
});

test("teams-cli: by its first argument or by the AppImage's name, with the same fallback", (t) => {
    const w = setup({ bundles: [0] });
    t.after(() => rmSync(w, { recursive: true, force: true }));
    let r = run(w, { args: ["teams-cli", "--version"] });
    assert.match(r.started, /^teams-cli --version \| LD=unset /);
    r = run(w, { args: ["--version"], argv0: "/home/u/bin/teams-cli" });
    assert.match(r.started, /^teams-cli --version \| /);
    r = run(w, { args: ["teams-cli"], ldout: MISSING[2], ldrc: "127" });
    assert.equal(r.stderr, NOTE);
    assert.match(r.started, new RegExp(`^teams-cli  \\| LD=${join(w, "app/usr/lib/openssl3")} \\| FILE=.*bundle0 `));
});
