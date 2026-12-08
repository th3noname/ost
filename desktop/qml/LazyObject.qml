import QtQuick

// A popup or window made on first use (TASK-0492), not with the view that
// holds it: at idle, closed popups held about 70% of the app's objects.
// `get()` makes it (in `parentItem`, where it was declared before) and
// returns it; `item` is it once made, null before. Once made it is kept,
// so what it remembers (a tab, a scroll position) stays as it was.
QtObject {
    /// What to make.
    property Component component: null
    /// Its parent: the item it was declared in.
    property QtObject parentItem: null
    /// The object, once made (null before).
    property QtObject item: null
    function get() {
        if (!item && component) item = component.createObject(parentItem)
        return item
    }
}
