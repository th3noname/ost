// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Every QML and JavaScript file in desktop/qml is built in (TASK-0938).
//! Shared by build.rs, which stops the build on a file none of its lists
//! has, and the desktop app's tests.
//!
//! build.rs compiles in only the `.qml` and `.js` files its lists name. One
//! it doesn't list builds fine and is missing at run time: a Loader or a
//! type that names it finds nothing. This used to be a cargo warning, and a
//! new component (SearchCarousel.qml) was left out without anyone seeing it.

use std::fmt::Write as _;

/// The `.qml` and `.js` files among `names` (file names in desktop/qml) that
/// `listed` doesn't have, as `qml/<name>`, sorted. `listed` is asked with
/// that same `qml/<name>`. Other files don't count: the `.mjs` modules (build.rs
/// adds every one itself), anything else, and an editor's dotfiles
/// (`.#Main.qml`, a lock file).
pub fn unlisted<'a>(
    names: impl IntoIterator<Item = &'a str>,
    listed: impl Fn(&str) -> bool,
) -> Vec<String> {
    let mut out: Vec<String> = names
        .into_iter()
        .filter(|name| !name.starts_with('.'))
        .filter(|name| {
            matches!(
                std::path::Path::new(name)
                    .extension()
                    .and_then(|e| e.to_str()),
                Some("qml" | "js")
            )
        })
        .map(|name| format!("qml/{name}"))
        .filter(|rel| !listed(rel))
        .collect();
    out.sort();
    out
}

/// The build error for `unlisted` files (from [`unlisted`]): each one, and
/// the list in desktop/build.rs to add it to.
pub fn error(unlisted: &[String]) -> String {
    let mut out = String::from(
        "desktop/qml has files that desktop/build.rs doesn't list, so they wouldn't be \
         built in (a Loader or a type that names one would find nothing at run time):\n",
    );
    for rel in unlisted {
        let _ = writeln!(
            out,
            "  desktop/{rel}: add \"{rel}\" to `qml` in desktop/build.rs \
             (to `harness_qml` if only test-harness builds use it)"
        );
    }
    out
}
