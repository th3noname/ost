// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! `WindowTool`: a QML item that tells and sets what QML can't about the
//! window it is in.
//!
//! - `exposed()`: whether the desktop shows the window. A Wayland client is
//!   never told it was minimized (Qt's `visibility` stays `Windowed` after
//!   KWin's, GNOME's or Hyprland's minimize, a move to another workspace,
//!   a click on its taskbar button): the compositor only stops drawing it,
//!   which Qt reports as the window no longer being exposed (xdg-shell's
//!   `suspended` state, or frame callbacks that stop coming). Teams' compact
//!   call view opens on exactly that (CallWindow.qml).
//! - `layerPrepare` / `layerPlace`: make the window a wlr-layer-shell
//!   surface (where the compositor has one: KDE Plasma, Hyprland, Sway…)
//!   and anchor it, as a floating always-on-top window Teams places itself
//!   needs on Wayland, where an app can neither place its windows nor keep
//!   them above others (src/native.cpp).

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!(<QtQuick/QQuickItem>);
        type QQuickItem;
        include!(<QtCore/QObject>);
        type QObject;
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[base = QQuickItem]
        type WindowTool = super::WindowToolRust;
    }

    unsafe extern "RustQt" {
        /// Whether this item's window is shown on the screen now (false
        /// while minimized, on another workspace or not yet shown).
        #[qinvokable]
        fn exposed(self: Pin<&mut WindowTool>) -> bool;

        /// Before the window first shows: make it a layer-shell surface on
        /// `layer` (2 top, 3 overlay) that takes the keyboard only when
        /// clicked and shows without taking focus, named `scope`. False
        /// where there is no layer shell (X11, GNOME): the window stays an
        /// ordinary one.
        #[qinvokable]
        #[cxx_name = "layerPrepare"]
        fn layer_prepare(self: Pin<&mut WindowTool>, scope: &QString, layer: i32) -> bool;

        /// Anchor the layer surface to the work area's edges in `anchors`
        /// (top 1, bottom 2, left 4, right 8) with these margins.
        #[qinvokable]
        #[cxx_name = "layerPlace"]
        fn layer_place(
            self: Pin<&mut WindowTool>,
            anchors: i32,
            left: i32,
            top: i32,
            right: i32,
            bottom: i32,
        );

        /// The layer surface's exclusive zone (-1: placed against the
        /// output's edges, ignoring panels' zones), and its output the
        /// window's own screen (not the compositor's choice). Where
        /// LayerShellQt can't, nothing changes.
        #[qinvokable]
        #[cxx_name = "layerOverlay"]
        fn layer_overlay(self: Pin<&mut WindowTool>);

        /// The window's frame with its alpha (src/native.cpp ost_item_window_alpha): saved to
        /// `path` (a PNG; empty: not saved), and as JSON where its alpha is below 255 and the
        /// window's surface format. Empty on failure. For the overlap scan (OverlapScan.qml).
        #[qinvokable]
        #[cxx_name = "alphaScan"]
        fn alpha_scan(self: Pin<&mut WindowTool>, path: &QString) -> QString;

        /// A pointer move with no button to (`x`, `y`) in the window, logical pixels
        /// (src/native.cpp ost_item_window_hover): the mouse resting there, so hovered states
        /// follow. For the overlap scan's hovered states (OverlapScan.qml). False without a window.
        #[qinvokable]
        #[cxx_name = "hoverAt"]
        fn hover_at(self: Pin<&mut WindowTool>, x: f64, y: f64) -> bool;

        /// A Rectangle's border without making it (src/native.cpp ost_rect_border): JSON
        /// `{"width": w, "color": "#AARRGGBB"}`, empty when the rectangle has no border object (none
        /// set or read, so none drawn). Reading `border` from QML makes one, and Qt then draws the
        /// rectangle black once its colour goes fully transparent (QTBUG-137166). For the overlap scan.
        ///
        /// # Safety
        /// `rect` is null or a live QObject (QML passes an item of the window).
        #[qinvokable]
        #[cxx_name = "rectBorder"]
        unsafe fn rect_border(self: Pin<&mut WindowTool>, rect: *mut QObject) -> QString;
    }

    // QQuickItem takes a QQuickItem parent; QML parents it.
    impl cxx_qt::Constructor<()> for WindowTool {}
}

use core::pin::Pin;
use cxx_qt_lib::QString;

unsafe extern "C" {
    /// Whether `item`'s window is exposed (src/native.cpp).
    fn ost_item_window_exposed(item: *mut core::ffi::c_void) -> bool;
    /// Make `item`'s window a layer-shell surface (src/native.cpp).
    fn ost_item_layer_prepare(
        item: *mut core::ffi::c_void,
        scope: *const core::ffi::c_char,
        layer: i32,
    ) -> bool;
    /// Its layer-shell window: exclusive zone -1, on its QWindow's screen
    /// (src/native.cpp).
    fn ost_item_layer_overlay(item: *mut core::ffi::c_void);
    /// A pointer move with no button to scene point (x, y) of `item`'s window (src/native.cpp).
    fn ost_item_window_hover(item: *mut core::ffi::c_void, x: f64, y: f64) -> bool;
    /// A Rectangle's existing border's width and ARGB colour; false when it has none (src/native.cpp).
    fn ost_rect_border(obj: *mut core::ffi::c_void, width: *mut f64, argb: *mut u32) -> bool;
    fn ost_item_window_alpha(
        item: *mut core::ffi::c_void,
        path: *const core::ffi::c_char,
        out: *mut core::ffi::c_char,
        cap: usize,
    ) -> usize;
    /// Anchor `item`'s layer-shell window (src/native.cpp).
    fn ost_item_layer_place(
        item: *mut core::ffi::c_void,
        anchors: i32,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    );
}

#[derive(Default)]
pub struct WindowToolRust;

impl cxx_qt::Constructor<()> for qobject::WindowTool {
    type BaseArguments = ();
    type InitializeArguments = ();
    type NewArguments = ();

    fn route_arguments(_: ()) -> ((), (), ()) {
        ((), (), ())
    }

    fn new(_: ()) -> WindowToolRust {
        WindowToolRust
    }
}

impl qobject::WindowTool {
    fn item(self: Pin<&mut Self>) -> *mut core::ffi::c_void {
        crate::ffi::item_ptr::<_, qobject::QQuickItem>(self)
    }

    pub fn exposed(self: Pin<&mut Self>) -> bool {
        // SAFETY: `self.item()` is this live WindowTool as its QQuickItem;
        // QML calls this on the GUI thread, and native.cpp only reads its
        // window (null-checked) during the call, keeping no pointer.
        unsafe { ost_item_window_exposed(self.item()) }
    }

    pub fn layer_prepare(self: Pin<&mut Self>, scope: &QString, layer: i32) -> bool {
        let Ok(scope) = std::ffi::CString::new(scope.to_string()) else {
            return false;
        };
        // SAFETY: as in exposed; `scope` is NUL-terminated and outlives the
        // call (native.cpp copies it into a QString).
        unsafe { ost_item_layer_prepare(self.item(), scope.as_ptr(), layer) }
    }

    pub fn layer_place(
        self: Pin<&mut Self>,
        anchors: i32,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    ) {
        // SAFETY: as in exposed.
        unsafe { ost_item_layer_place(self.item(), anchors, left, top, right, bottom) }
    }

    pub fn layer_overlay(self: Pin<&mut Self>) {
        // SAFETY: as in exposed.
        unsafe { ost_item_layer_overlay(self.item()) }
    }

    pub fn hover_at(self: Pin<&mut Self>, x: f64, y: f64) -> bool {
        // SAFETY: as in exposed.
        unsafe { ost_item_window_hover(self.item(), x, y) }
    }

    /// # Safety
    /// `rect` is null or a live QObject.
    pub unsafe fn rect_border(self: Pin<&mut Self>, rect: *mut qobject::QObject) -> QString {
        let (mut width, mut argb) = (0.0f64, 0u32);
        // SAFETY: `rect` per this function's contract (native.cpp only reads it and its children on
        // the GUI thread, where QML calls this); `width` and `argb` are live locals.
        if !unsafe { ost_rect_border(rect as *mut core::ffi::c_void, &mut width, &mut argb) } {
            return QString::default();
        }
        QString::from(format!("{{\"width\":{width},\"color\":\"#{argb:08X}\"}}").as_str())
    }

    pub fn alpha_scan(mut self: Pin<&mut Self>, path: &QString) -> QString {
        let Ok(path) = std::ffi::CString::new(path.to_string()) else {
            return QString::default();
        };
        let mut buf: Vec<u8> = vec![0; 64 * 1024];
        for _ in 0..2 {
            let item = self.as_mut().item();
            // SAFETY: as in exposed; `buf` is writable for its length, and the C++ side writes at
            // most `cap` bytes (the JSON and its terminating zero) or nothing.
            let n = unsafe {
                ost_item_window_alpha(item, path.as_ptr(), buf.as_mut_ptr().cast(), buf.len())
            };
            if n == 0 {
                return QString::default();
            }
            if n < buf.len() {
                return QString::from(String::from_utf8_lossy(&buf[..n]).as_ref());
            }
            buf = vec![0; n + 1];
        }
        QString::default()
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    // native.cpp's rule for the keyboard of OST's layer-shell windows
    // (TASK-1085): the state's bits and the events, as there.
    unsafe extern "C" {
        fn ost_layer_keys_step(state: u32, event: i32) -> u32;
        fn ost_layer_keys_mode(state: u32) -> i32;
        fn ost_layer_keys_press_event(source: i32) -> i32;
    }
    const ENTER: i32 = 0;
    const LEAVE: i32 = 1;
    const ACTIVATED: i32 = 2;
    const DEACTIVATED: i32 = 3;
    const HIDDEN: i32 = 4;
    const TOUCH_OR_PEN: i32 = 5;
    const PRESS_OVER: i32 = 6;
    const MOUSE_PRESS: i32 = 7;
    const ON_DEMAND: i32 = 2;
    const NONE: i32 = 0;

    /// The modes after each event, from a window just shown.
    fn modes(events: &[i32]) -> Vec<i32> {
        let mut state = 0;
        events
            .iter()
            .map(|&e| {
                // SAFETY: pure functions of their arguments (native.cpp).
                unsafe {
                    state = ost_layer_keys_step(state, e);
                    ost_layer_keys_mode(state)
                }
            })
            .collect()
    }

    #[test]
    fn a_layer_window_takes_the_keyboard_only_by_the_persons_own_action() {
        // SAFETY: as in modes.
        let shown = unsafe { ost_layer_keys_mode(0) };
        assert_eq!(shown, NONE, "shown without the keyboard");
        assert_eq!(modes(&[ENTER, LEAVE]), [ON_DEMAND, NONE]);
    }

    #[test]
    fn the_pointer_leaving_gives_the_keyboard_back_even_while_it_holds_it() {
        // Hovered (Hyprland and sway give an on-demand layer surface the
        // keyboard on motion) or clicked, then the pointer goes: none at
        // once, so the window that had the keyboard gets it back.
        assert_eq!(
            modes(&[ENTER, ACTIVATED, LEAVE, DEACTIVATED]),
            [ON_DEMAND, ON_DEMAND, NONE, NONE]
        );
        assert_eq!(
            modes(&[TOUCH_OR_PEN, ENTER, ACTIVATED, LEAVE]),
            [ON_DEMAND, ON_DEMAND, ON_DEMAND, NONE]
        );
    }

    #[test]
    fn hidden_under_the_pointer_it_shows_again_without_the_keyboard() {
        // The compact call window: closed by a click in it, the pointer
        // still there, shown again later (prepared only once).
        assert_eq!(
            modes(&[ENTER, ACTIVATED, HIDDEN]),
            [ON_DEMAND, ON_DEMAND, NONE]
        );
        assert_eq!(modes(&[ENTER, HIDDEN]), [ON_DEMAND, NONE]);
    }

    #[test]
    fn focus_lost_while_the_pointer_is_over_it_then_the_pointer_leaves() {
        assert_eq!(
            modes(&[ENTER, ACTIVATED, DEACTIVATED, LEAVE]),
            [ON_DEMAND, ON_DEMAND, ON_DEMAND, NONE]
        );
    }

    #[test]
    fn a_touch_or_pen_press_lets_it_take_the_keyboard() {
        // No pointer comes with them: on-demand until it is active, or
        // for 1 s.
        assert_eq!(
            modes(&[TOUCH_OR_PEN, ACTIVATED, PRESS_OVER]),
            [ON_DEMAND, ON_DEMAND, ON_DEMAND]
        );
        assert_eq!(modes(&[TOUCH_OR_PEN, PRESS_OVER]), [ON_DEMAND, NONE]);
        assert_eq!(
            modes(&[TOUCH_OR_PEN, ACTIVATED, DEACTIVATED]),
            [ON_DEMAND, ON_DEMAND, NONE]
        );
    }

    #[test]
    fn a_mouse_press_after_letting_go_under_the_pointer_asks_again() {
        // Let go with the pointer resting on it (a hidden window shown
        // again, a banner's hold ended): no Enter comes; the person's own
        // click there makes it on-demand again.
        assert_eq!(
            modes(&[ENTER, HIDDEN, MOUSE_PRESS, LEAVE]),
            [ON_DEMAND, NONE, ON_DEMAND, NONE]
        );
    }

    #[test]
    fn only_a_real_mouse_press_counts() {
        // Qt::MouseEventSource: 0 not synthesized; 1 by the system, 2 by
        // Qt (a touch or pen press nobody took), 3 by the application.
        // SAFETY: as in modes.
        let events: Vec<i32> = (0..4)
            .map(|s| unsafe { ost_layer_keys_press_event(s) })
            .collect();
        assert_eq!(events, [MOUSE_PRESS, -1, -1, -1]);
    }
}
