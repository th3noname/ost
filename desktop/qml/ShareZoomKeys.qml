// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick

// Teams' keys for zooming someone's shared screen (ZoomInScreenSharing …
// ZoomPanContentRight; TASK-0620, TASK-0626): Alt+Shift with + or =,
// - or _, 0, and the arrows (and the keypad's + - 0, which Qt reads as
// Alt+ without Shift), on the call window while a share is being viewed.
// They zoom in, out, reset and pan 20 px through ShareZoom.
Item {
    id: keys
    /// The shared screen being viewed (the call window's viewedZoom: a
    /// ShareZoom), or null: no share, no keys.
    property ShareZoom zoom: null

    Shortcut { sequences: ["Alt+Shift+=", "Alt+Shift++", "Alt++"]; enabled: !!keys.zoom; onActivated: keys.zoom.zoomIn() }
    Shortcut { sequences: ["Alt+Shift+-", "Alt+Shift+_", "Alt+_"]; enabled: !!keys.zoom; onActivated: keys.zoom.zoomOut() }
    Shortcut { sequences: ["Alt+Shift+0", "Alt+Shift+)", "Alt+)"]; enabled: !!keys.zoom; onActivated: keys.zoom.reset() }
    Shortcut { sequence: "Alt+Shift+Up"; enabled: !!keys.zoom; onActivated: keys.zoom.panBy(0, -1) }
    Shortcut { sequence: "Alt+Shift+Down"; enabled: !!keys.zoom; onActivated: keys.zoom.panBy(0, 1) }
    Shortcut { sequence: "Alt+Shift+Left"; enabled: !!keys.zoom; onActivated: keys.zoom.panBy(-1, 0) }
    Shortcut { sequence: "Alt+Shift+Right"; enabled: !!keys.zoom; onActivated: keys.zoom.panBy(1, 0) }
}
