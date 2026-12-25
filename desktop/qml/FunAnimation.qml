// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick

import com.ost.desktop
// A GIF or sticker from Giphy or Teams' static content (`url`), played from
// OST's disk cache through the engine's checked fetch (backend.funImage),
// never loaded from the network by Qt itself (TASK-0583). While it shows,
// its file stays on disk: the GIF cache makes room by deleting others, and
// the player opens the file again each time it starts over.
AnimatedImage {
    id: fun
    property string url: ""
    property string pinnedUrl: ""
    source: { Backends.core.emoticonsVersion; return Backends.core.funImage(fun.url) }
    asynchronous: true
    function pin() {
        if (fun.pinnedUrl === fun.url) return
        if (fun.pinnedUrl) Backends.core.pinFunImage(fun.pinnedUrl, false)
        fun.pinnedUrl = fun.url
        if (fun.pinnedUrl) Backends.core.pinFunImage(fun.pinnedUrl, true)
    }
    onUrlChanged: pin()
    Component.onCompleted: pin()
    Component.onDestruction: if (fun.pinnedUrl) Backends.core.pinFunImage(fun.pinnedUrl, false)
}
