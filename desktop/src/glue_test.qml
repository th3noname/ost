import QtQuick
import com.ost.desktop

// --glue-test (test harness, TASK-0591): the C++ glue QML calls, offscreen,
// each through the item QML uses. RichText (src/richtext.cpp) formats,
// reads, exports and imports a compose box, finds a received message's
// inline code and its lines' baselines, and fills, reads and places the
// chips of a plain-text box; KeyTyper (src/webengine.cpp) types into a
// text field, drags across an area and hovers and clicks. GLUE ok / FAIL
// lines; exits 0 when every check passes.
Window {
    id: win
    width: 640; height: 480; visible: true
    property int failures: 0
    function check(name, ok, detail) {
        console.log("GLUE " + (ok ? "ok " : "FAIL ") + name + (ok ? "" : " " + detail))
        if (!ok) failures++
    }
    function parse(s) { try { return JSON.parse(s) } catch (e) { return undefined } }

    Column {
        spacing: 4
        TextEdit { id: compose; width: 400; height: 60; textFormat: TextEdit.RichText; RichText { id: rich } }
        TextEdit { id: draft; width: 400; height: 60; textFormat: TextEdit.RichText; RichText { id: draftRich } }
        TextEdit {
            id: received
            width: 400; height: 60; readOnly: true; wrapMode: TextEdit.Wrap; textFormat: TextEdit.RichText
            text: "before <span style=\"font-family:'OST Glue Mono'\">inline code</span> after"
            RichText { id: receivedRich }
        }
        TextEdit { id: chips; width: 400; height: 40; textFormat: TextEdit.PlainText; RichText { id: chipRich } }
        TextInput { id: input; width: 400; height: 30 }
        Rectangle {
            id: dragTarget
            width: 400; height: 30
            MouseArea {
                id: dragArea
                anchors.fill: parent
                property var seen: ({ pressX: -1, moves: 0, releaseX: -1 })
                onPressed: m => seen.pressX = Math.round(m.x)
                onPositionChanged: m => { if (pressed) seen.moves++ }
                onReleased: m => seen.releaseX = Math.round(m.x)
            }
        }
        Rectangle {
            id: target
            width: 100; height: 40
            MouseArea { id: area; anchors.fill: parent; hoverEnabled: true; property int clicks: 0; onClicked: clicks++ }
        }
    }
    KeyTyper { id: typer }

    function richText() {
        // ost_rich_apply, ost_rich_state, ost_rich_export.
        compose.text = "hello world"
        rich.apply(0, 5, "bold", "")
        const bold = parse(rich.state(2)), plain = parse(rich.state(8))
        check("apply and state", bold && bold.bold === true && plain && plain.bold === false, rich.state(2) + " " + rich.state(8))
        const html = rich.exportHtml()
        check("export", /<b>hello<\/b>/.test(html) && html.indexOf(" world") >= 0, html)
        // ost_rich_import: the export back into an empty box, as a draft.
        draftRich.importHtml(html, "#6264a7")
        check("import", /<b>hello<\/b>/.test(draftRich.exportHtml()) && parse(draftRich.state(2)).bold === true, draftRich.exportHtml())
        // ost_rich_regions: a code block over the draft.
        draftRich.apply(0, 0, "codeblock", "")
        const regions = parse(draftRich.regions())
        check("regions", regions && regions.length === 1 && regions[0].kind === "code", draftRich.regions())
        // Out of range and on no box: nothing breaks.
        rich.apply(-5, 100000, "italic", "")
        check("state past the end", parse(rich.state(100000)) !== undefined, rich.state(100000))
    }

    function chipBoxes() {
        // ost_rich_chips_load, ost_rich_chips_raw, ost_rich_chip_boxes, ost_rich_chip_insert.
        chipRich.chipsLoad(JSON.stringify([{ text: "Call " }, { kind: "contact", name: "Ada \"A\"", mri: "8:orgid:1", tenantId: "t", w: 40, h: 20 }, { text: " now" }]))
        check("chips raw", chipRich.chipsRaw() === "Call <contact name=\"Ada A\" mri=\"8:orgid:1\" tenantId=\"t\"> now", chipRich.chipsRaw())
        let boxes = parse(chipRich.chipBoxes())
        check("chip boxes", boxes && boxes.length === 1 && boxes[0].pos === 5 && boxes[0].w === 40 && boxes[0].x > 0, chipRich.chipBoxes())
        const after = chipRich.chipInsert(0, 0, JSON.stringify({ kind: "route", name: "Bob", mri: "8:orgid:2", tenantId: "t", w: 30, h: 20 }))
        boxes = parse(chipRich.chipBoxes())
        check("chip insert", after === 2 && chipRich.chipsRaw().indexOf("<route name=\"Bob\"") === 0 && boxes && boxes.length === 2,
              after + " " + chipRich.chipsRaw())
    }

    function receivedText(round) {
        // ost_rich_dpr, ost_rich_code_runs (twice: the room is given, then
        // the laid-out text's boxes), ost_rich_line_ascents.
        const r = parse(receivedRich.codeBoxes("OST Glue Mono"))
        const ok = r && r.dpr > 0 && r.boxes.length === 1 && r.boxes[0].w > 0 && r.boxes[0].h > 0
        if (round === 0) return
        check("code boxes", ok, receivedRich.codeBoxes("OST Glue Mono"))
        const lines = parse(receivedRich.spellingMarkLines("[0, 9, 100000]"))
        check("spelling mark lines", lines && lines.length === 3 && lines[0] > 0 && lines[1] > 0 && lines[2] === null,
              receivedRich.spellingMarkLines("[0, 9, 100000]"))
    }

    function pos(item, x, y) { return item.mapToItem(typer, x, y) }

    property int step: 0
    Timer {
        interval: 100; repeat: true; running: true
        onTriggered: {
            switch (win.step++) {
            case 0:
                win.richText()
                win.chipBoxes()
                win.receivedText(0)
                // ost_type_keys: letters, a Backspace.
                win.requestActivate()
                input.forceActiveFocus()
                typer.typeText("abc\bd e")
                break
            case 1: {
                check("type keys", input.text === "abd e", JSON.stringify(input.text))
                win.receivedText(1)
                // ost_mouse_drag: press, moves, release, over about 360 ms.
                const a = pos(dragTarget, 10, 15), b = pos(dragTarget, 390, 15)
                typer.drag(a.x, a.y, b.x, b.y)
                break
            }
            case 6: {
                const d = dragArea.seen
                check("mouse drag", d.pressX === 10 && d.moves >= 8 && d.releaseX === 390, JSON.stringify(d))
                // ost_mouse_move: a hover, then a press and a release.
                const c = pos(target, 50, 20)
                typer.hover(c.x, c.y, 0)
                check("mouse hover", area.containsMouse, "")
                typer.hover(c.x, c.y, 1)
                typer.hover(c.x, c.y, 2)
                check("mouse click", area.clicks === 1, area.clicks)
                console.log("GLUE done, failures: " + win.failures)
                Qt.exit(win.failures ? 1 : 0)
                break
            }
            }
        }
    }
}
