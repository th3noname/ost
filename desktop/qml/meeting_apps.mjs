// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// The in-meeting Apps pane's "Add a new app" list in Teams' order
// (TASK-1093). Read live on 2026-12-24 in Teams desktop 26334.1708.5530.6563
// (testpc2, ost-test2, a test meeting's Apps pane, all ten it lists):
// 123 Notetaker AI, 123 Polls & Surveys, 123 Timer and Clock by BlueSky,
// AI Meeting Notes TeamsMaestro, AI Producer, AIrepoto, AMN Interpreting,
// ASC Live View, AccureMD, Achievers. Capitals come before small letters
// ("ASC" before "Acc"): an ordinal sort by name, by character code, not a
// locale's. Tested by desktop/tests/meeting_apps.test.mjs.

/// Teams' order of two app names: by character code.
export function byName(a, b) {
    const x = (a && a.name) || "";
    const y = (b && b.name) || "";
    return x < y ? -1 : x > y ? 1 : 0;
}

/// The apps of the store's `collections` a meeting can add: each once,
/// none the meeting already has as a tab (`tabs`' app_id), in Teams'
/// order.
export function addableApps(collections, tabs) {
    const seen = new Set();
    const out = [];
    for (const c of collections || [])
        for (const a of (c && c.apps) || [])
            if (a && !seen.has(a.id) && !(tabs || []).some(t => t.app_id === a.id)) {
                seen.add(a.id);
                out.push(a);
            }
    return out.sort(byName);
}
