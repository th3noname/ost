// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// The files of a message that couldn't go, back in its chat's box
// (TASK-1014): the box's file lines as the backend hands them back
// (ChatBackend's composeReturned and takeReturnedFiles), into what a
// Conversation's box holds. desktop/tests/returned_files.test.mjs runs it
// under Node.
//
// A line is a path on this device, "uploaded:" with a file uploaded for
// the try that didn't go ({path, record, size, mtime}: its record goes on
// the next Send, not uploaded again, unless the file changed since: the
// backend checks its size and time; the time, in ns, is a string, kept as
// it is: as a number above 2^53 JavaScript would round it), "reshare:" ({id, path}: a personal
// account's older file sent instead) or "cloud:" (a OneDrive or SharePoint
// file, shared again on the next Send).

const UPLOADED = "uploaded:";

function parse(text) {
    try { return JSON.parse(text) } catch (e) { return null }
}

function baseName(path) {
    return String(path).split("/").pop()
}

/// `box` ({files, uploaded, reshared, cloud}: its local paths, the paths
/// uploaded already with their records, the paths reshared with their
/// older file, and its cloud cards) with `lines` added after what it holds:
/// a file it holds already isn't added twice. Returns the new
/// {files, uploaded, reshared, cloud} (`cloud`: the cards to add, each with
/// `seq` from `nextSeq`).
export function merge(box, lines, nextSeq) {
    const files = box.files.slice()
    const uploaded = Object.assign({}, box.uploaded)
    const reshared = Object.assign({}, box.reshared)
    const cloud = []
    const addPath = p => { if (p && files.indexOf(p) < 0) { files.push(p); return true } return false }
    for (const line of lines || []) {
        const l = String(line)
        if (l.startsWith(UPLOADED)) {
            const v = parse(l.slice(UPLOADED.length))
            if (!v || !v.path || !v.record) continue
            // (A time that isn't a string was rounded: it never matches,
            // and the file is uploaded again.)
            if (addPath(v.path) || !reshared[v.path]) uploaded[v.path] = { record: v.record, size: v.size, mtime: typeof v.mtime === "string" ? v.mtime : "" }
        } else if (l.startsWith("reshare:")) {
            const v = parse(l.slice("reshare:".length))
            if (!v || !v.path || !v.id) continue
            addPath(v.path)
            if (!uploaded[v.path]) reshared[v.path] = { id: v.id, name: baseName(v.path) }
        } else if (l.startsWith("cloud:")) {
            const f = parse(l.slice("cloud:".length))
            if (!f || !f.name) continue
            const key = f.object_url || f.name
            if (box.cloud.some(c => c.key === key) || cloud.some(c => c.key === key)) continue
            cloud.push({ key: key, name: f.name, kind: f.kind || "", file: f, seq: nextSeq() })
        } else {
            addPath(l)
        }
    }
    return { files: files, uploaded: uploaded, reshared: reshared, cloud: cloud }
}

/// The line the backend sends for the box's file `path`: its record when
/// it was uploaded for an earlier try, its older file when reshared, else
/// the path.
export function lineFor(path, uploaded, reshared) {
    const u = uploaded[path]
    if (u) return UPLOADED + JSON.stringify({ path: path, record: u.record, size: u.size, mtime: u.mtime })
    if (reshared[path]) return "reshare:" + JSON.stringify({ id: reshared[path].id, path: path })
    return path
}

/// `map` (path: what the box knows of it) for the box's `files` only: a
/// file taken out of the box takes its upload (and the rest) with it, so
/// adding it again uploads it again.
export function only(map, files) {
    const out = {}
    for (const k in map) if (files.indexOf(k) >= 0) out[k] = map[k]
    return out
}
