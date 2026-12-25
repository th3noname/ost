// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The one gate for links OST hands to the desktop (issue #34).
//!
//! Links come from content other people control: cards from bots,
//! webhooks, Workflows and connectors, message HTML, app manifests, tenant
//! settings. Teams opens only web, mail and phone links from them (its
//! card and message sanitizers drop every other scheme), so OST hands the
//! desktop the same four schemes and refuses the rest, `file:`, `smb:`,
//! `sftp:`, `davs:` and other apps' custom handlers among them. OST's own
//! internal links (`ost:`, `mention:` and the like) are handled in QML and
//! never leave the app.
//!
//! Local files OST itself saved (downloads, printed pages, feedback
//! details) open through [`local_path`], which takes a path, never a URL
//! from content.

use std::path::{Path, PathBuf};

/// How an allowed link opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkKind {
    /// http(s): in the browser chosen in Settings ▸ Files and links.
    Web,
    /// mailto: and tel: — the desktop's mail or phone app.
    System,
}

/// The schemes OST opens outside the app.
pub const ALLOWED_SCHEMES: [&str; 4] = ["https", "http", "mailto", "tel"];

/// A URL's scheme (RFC 3986: a letter, then letters, digits, `+`, `-`,
/// `.`), lower-cased; None when the text has none.
pub fn scheme(url: &str) -> Option<String> {
    let (s, _) = url.split_once(':')?;
    let mut chars = s.chars();
    let first = chars.next()?;
    if !first.is_ascii_alphabetic()
        || !chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    {
        return None;
    }
    Some(s.to_ascii_lowercase())
}

/// Whether OST may open this link outside the app, and how. Web links need
/// `//` and a host; mail and phone links something after the colon. Text
/// with whitespace or control characters around or inside the scheme is
/// refused rather than guessed at.
pub fn classify(url: &str) -> Option<LinkKind> {
    if url.is_empty() || url.chars().any(|c| c.is_control()) {
        return None;
    }
    let scheme = scheme(url)?;
    let rest = &url[scheme.len() + 1..];
    match scheme.as_str() {
        "https" | "http" => {
            let host = rest.strip_prefix("//")?;
            let host = host.split(['/', '?', '#']).next().unwrap_or("");
            let host = host.rsplit('@').next().unwrap_or("");
            (!host.is_empty() && !host.chars().any(char::is_whitespace)).then_some(LinkKind::Web)
        }
        "mailto" | "tel" => (!rest.trim().is_empty()).then_some(LinkKind::System),
        _ => None,
    }
}

/// A link from content (a card's markdown, a RichTextBlock's
/// selectAction, an app's manifest) as the value of an HTML `href="…"`:
/// escaped so it can't close the attribute or open a tag, and empty when
/// OST wouldn't open it, so the text shows without a link (as Teams'
/// sanitizer leaves it). `url` is plain text, not HTML.
pub fn link_href(url: &str) -> String {
    let url = url.trim();
    if classify(url).is_none() {
        return String::new();
    }
    let mut out = String::with_capacity(url.len());
    for c in url.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c => out.push(c),
        }
    }
    out
}

/// What a refusal logs: the scheme only (the rest may be personal or long).
pub fn refusal_note(url: &str) -> String {
    match scheme(url) {
        Some(s) => format!("refused a {s}: link"),
        None => "refused a link without a scheme".to_string(),
    }
}

/// Office files: the kind chat files open in the desktop's own app
/// (Settings ▸ Files and links ▸ Desktop app); every other chat file opens
/// on the web, never locally.
pub const OFFICE_EXTENSIONS: &[&str] = &[
    "doc", "docx", "docm", "dot", "dotx", "ppt", "pptx", "pptm", "pps", "ppsx", "pot", "potx",
    "xls", "xlsx", "xlsm", "xlsb", "xlt", "xltx",
];

/// What else a downloaded file may be opened with locally for a Preview:
/// viewers' kinds (PDF, pictures, plain text, sound and video), never
/// anything the desktop could run or render as a page (programs, scripts,
/// `.desktop` entries, HTML, SVG).
const VIEWER_EXTENSIONS: &[&str] = &[
    "pdf", "png", "jpg", "jpeg", "gif", "bmp", "webp", "txt", "csv", "rtf", "odt", "ods", "odp",
    "mp4", "m4a", "mp3", "wav", "webm", "mov",
];

/// Whether a file named `name` that someone else put in Teams and OST
/// fetched (a meeting's attachment on Preview, a OneDrive or SharePoint
/// file's Open in app) may be handed to the desktop's app for it: the chat
/// files' rule (Office files) plus viewers' kinds, an allowlist. Anything
/// else is only downloaded, so a shared `.desktop` entry, script or page
/// never reaches `xdg-open` from a click in OST.
pub fn previewable_locally(name: &str) -> bool {
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return false;
    };
    let ext = ext.to_ascii_lowercase();
    !stem.is_empty()
        && (OFFICE_EXTENSIONS.contains(&ext.as_str()) || VIEWER_EXTENSIONS.contains(&ext.as_str()))
}

/// A local path from QML: a `file://` URL (a FileDialog's choice, a
/// dropped file), percent-decoded as the URL it is (`%20`, non-ASCII,
/// `%23` for `#`), or a plain path as it is (review M3a). OST also builds
/// some `file://` addresses by hand (`"file://" + path`, not encoded): one
/// that can't be a file URL (a `?` or `#` in it) is taken as it is. Whether
/// a file exists never changes the meaning: a Save As destination is
/// decoded even when a file with the undecoded name is there.
pub fn file_url_to_path(path_or_url: &str) -> PathBuf {
    let Some(rest) = path_or_url.strip_prefix("file://") else {
        return PathBuf::from(path_or_url);
    };
    let decoded = reqwest::Url::parse(path_or_url)
        .ok()
        .filter(|u| u.query().is_none() && u.fragment().is_none())
        .and_then(|u| u.to_file_path().ok());
    decoded.unwrap_or_else(|| PathBuf::from(rest))
}

/// [`file_url_to_path`] as a string (lossy for a non-UTF-8 name).
pub fn file_url_to_path_string(path_or_url: &str) -> String {
    file_url_to_path(path_or_url).to_string_lossy().into_owned()
}

/// A local file or folder OST saved, as a path or a `file://` URL: its
/// resolved path when it exists inside one of `roots` (the folders OST
/// saves into), else None. Resolving first (symlinks, `..`) keeps a path
/// from leaving its root, so only what OST saved itself is opened.
pub fn local_path(path_or_url: &str, roots: &[PathBuf]) -> Option<PathBuf> {
    let roots: Vec<PathBuf> = roots
        .iter()
        .filter_map(|r| std::fs::canonicalize(r).ok())
        .collect();
    let found = |p: &str| {
        let path = Path::new(p);
        if !path.is_absolute() {
            return None;
        }
        let real = std::fs::canonicalize(path).ok()?;
        roots.iter().any(|r| real.starts_with(r)).then_some(real)
    };
    match path_or_url.strip_prefix("file://") {
        // OST builds some of these by hand ("file://" + path), so a path
        // that isn't percent-encoded is taken as it is.
        Some(rest) => teams_cli::text::percent_decode_strict(rest)
            .and_then(|p| found(&p))
            .or_else(|| found(rest)),
        None => found(path_or_url),
    }
}

/// The desktop's Downloads folder as `user-dirs.dirs` names it
/// (`XDG_DOWNLOAD_DIR="$HOME/…"`), which is where Qt's DownloadLocation
/// points; None when the file doesn't name one.
pub fn xdg_download_dir(user_dirs: &str, home: &Path) -> Option<PathBuf> {
    let line = user_dirs
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("XDG_DOWNLOAD_DIR="))?;
    let value = line["XDG_DOWNLOAD_DIR=".len()..].trim().trim_matches('"');
    let path = match value.strip_prefix("$HOME") {
        Some(rest) => home.join(rest.trim_start_matches('/')),
        None => PathBuf::from(value),
    };
    path.is_absolute().then_some(path)
}

/// The schemes this desktop would hand to some app (xdg-open's
/// `x-scheme-handler/<scheme>` associations in mimeapps.list,
/// mimeinfo.cache and .desktop files), plus the file and network-share
/// schemes file managers open themselves. OST installs a refusing handler
/// for each one it doesn't open (native.cpp), so nothing that reaches Qt's
/// QDesktopServices directly (a web view's external link, a stray call)
/// starts them either.
pub fn desktop_schemes() -> Vec<String> {
    // GIO's and KIO's own: files, shares, and their virtual places.
    const BUILT_IN: &str = "file smb cifs sftp ssh fish ftp ftps dav davs webdav webdavs nfs \
                            afp mtp admin trash recent network computer burn archive \
                            google-drive onedrive zip tar man help info ghelp settings";
    let mut out: Vec<String> = BUILT_IN.split_whitespace().map(str::to_string).collect();
    for file in mime_association_files() {
        if let Ok(text) = std::fs::read_to_string(&file) {
            out.extend(schemes_in(&text));
        }
    }
    out.sort();
    out.dedup();
    out.retain(|s| !ALLOWED_SCHEMES.contains(&s.as_str()));
    out
}

/// `x-scheme-handler/<scheme>` names in a mimeapps.list, mimeinfo.cache or
/// .desktop file.
pub fn schemes_in(text: &str) -> Vec<String> {
    const KEY: &str = "x-scheme-handler/";
    let mut out = Vec::new();
    let lower = text.to_ascii_lowercase();
    let mut at = 0;
    while let Some(i) = lower[at..].find(KEY) {
        let start = at + i + KEY.len();
        let end = lower[start..]
            .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')))
            .map_or(lower.len(), |e| start + e);
        let s = &lower[start..end];
        if s.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
            out.push(s.to_string());
        }
        at = end;
    }
    out
}

fn mime_association_files() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|h| h.join(".config")));
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|h| h.join(".local/share")));
    let data_dirs = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".to_string());
    let mut files = Vec::new();
    if let Some(c) = config {
        files.push(c.join("mimeapps.list"));
    }
    let mut apps: Vec<PathBuf> = data_home
        .into_iter()
        .map(|d| d.join("applications"))
        .collect();
    apps.extend(std::env::split_paths(&data_dirs).map(|d| d.join("applications")));
    for dir in apps {
        files.push(dir.join("mimeapps.list"));
        files.push(dir.join("mimeinfo.cache"));
        // .desktop files not yet in a mimeinfo.cache (a user's own).
        if let Ok(entries) = std::fs::read_dir(&dir) {
            files.extend(
                entries
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.extension().is_some_and(|e| e == "desktop")),
            );
        }
    }
    files
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn web_mail_and_phone_links_open() {
        assert_eq!(classify("https://example.com/a?b#c"), Some(LinkKind::Web));
        assert_eq!(classify("HTTP://Example.com"), Some(LinkKind::Web));
        assert_eq!(classify("https://user@example.com/"), Some(LinkKind::Web));
        assert_eq!(
            classify("mailto:someone@example.com?subject=Hi"),
            Some(LinkKind::System)
        );
        assert_eq!(
            classify("MAILTO:someone@example.com"),
            Some(LinkKind::System)
        );
        assert_eq!(classify("tel:+15551234567"), Some(LinkKind::System));
    }

    #[test]
    fn every_other_scheme_is_refused() {
        for url in [
            "file:///etc/passwd",
            "file://host/share/x.desktop",
            "smb://attacker.example/share",
            "sftp://attacker.example/",
            "davs://attacker.example/dav",
            "ftp://example.com/",
            "javascript:alert(1)",
            "data:text/html,<b>x</b>",
            "vscode://file/etc/passwd",
            "steam://run/1",
            "ms-word:ofe|u|https://example.com/a.docx",
            "msteams://teams.microsoft.com/l/chat/0/0",
            "ost:notes-tab",
            "mention:8:orgid:x",
        ] {
            assert_eq!(classify(url), None, "{url}");
        }
    }

    #[test]
    fn malformed_links_are_refused() {
        for url in [
            "",
            "example.com",
            "/etc/passwd",
            "-https://example.com",
            " https://example.com",
            "https:example.com",
            "https:/example.com",
            "https://",
            "https:///path",
            "https://user@/x",
            "https://exa mple.com/",
            "https://example.com/\nfile:///x",
            "mailto:",
            "tel: ",
            "1https://example.com",
        ] {
            assert_eq!(classify(url), None, "{url:?}");
        }
    }

    #[test]
    fn refusals_log_only_the_scheme() {
        assert_eq!(
            refusal_note("smb://host/secret-share"),
            "refused a smb: link"
        );
        assert_eq!(refusal_note("FILE:///home/me"), "refused a file: link");
        assert_eq!(refusal_note("no scheme"), "refused a link without a scheme");
    }

    #[test]
    fn previews_open_only_documents_and_viewers_kinds() {
        for ok in [
            "Agenda.docx",
            "deck.PPTX",
            "budget.xlsx",
            "notes.pdf",
            "map.png",
            "a.b.txt",
            "Recording.MP4",
        ] {
            assert!(previewable_locally(ok), "{ok}");
        }
        for bad in [
            "setup.exe",
            "run.sh",
            "app.desktop",
            "page.html",
            "page.htm",
            "logo.svg",
            "tool.AppImage",
            "x.jar",
            "archive.zip",
            "start.py",
            "x.desktop.",
            "pdf",
            "noextension",
            ".pdf",
            "",
        ] {
            assert!(!previewable_locally(bad), "{bad}");
        }
    }

    #[test]
    fn file_urls_become_decoded_paths() {
        use std::path::PathBuf;
        // A FileDialog's URL: spaces, non-ASCII, `#` and `%` encoded.
        assert_eq!(
            file_url_to_path("file:///home/u/My%20Docs/caf%C3%A9%20%23%25.csv"),
            PathBuf::from("/home/u/My Docs/café #%.csv")
        );
        // Plain paths stay as they are, `%20` and all.
        assert_eq!(
            file_url_to_path("/home/u/a%20b.png"),
            PathBuf::from("/home/u/a%20b.png")
        );
        assert_eq!(file_url_to_path(""), PathBuf::new());
        // A hand-built address ("file://" + path): what only makes sense
        // unencoded is taken as it is.
        assert_eq!(
            file_url_to_path("file:///tmp/ost no such #1.png"),
            PathBuf::from("/tmp/ost no such #1.png")
        );
        assert_eq!(
            file_url_to_path("file:///tmp/ost-no-such?x.png"),
            PathBuf::from("/tmp/ost-no-such?x.png")
        );
        // A Save As choice is decoded even when a file with the undecoded
        // name exists (it is not the one chosen).
        let dir = std::env::temp_dir().join(format!("ost-file-url-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let literal = dir.join("report%20final.pdf");
        std::fs::write(&literal, b"x").unwrap();
        let url = format!("file://{}", literal.display());
        assert_eq!(file_url_to_path(&url), dir.join("report final.pdf"));
        // …and one whose encoded URL names it.
        let spaced = dir.join("a b.txt");
        std::fs::write(&spaced, b"x").unwrap();
        let url = format!("file://{}", spaced.display()).replace(' ', "%20");
        assert_eq!(file_url_to_path(&url), spaced);
        assert_eq!(file_url_to_path_string(&url), spaced.display().to_string());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn local_paths_must_be_absolute_and_exist() {
        let dir = std::fs::canonicalize(std::env::temp_dir()).unwrap();
        let roots = [dir.clone()];
        let d = dir.display().to_string();
        assert_eq!(local_path(&d, &roots), Some(dir.clone()));
        assert_eq!(
            local_path(&format!("file://{d}"), &roots),
            Some(dir.clone())
        );
        assert_eq!(local_path("relative/path", &roots), None);
        assert_eq!(local_path("/no/such/ost/path/at/all", &roots), None);
        assert_eq!(local_path("smb://host/share", &roots), None);
        assert_eq!(local_path("file://%zz", &roots), None);
        let spaced = dir.join("ost link gate test");
        std::fs::create_dir_all(&spaced).unwrap();
        assert_eq!(
            local_path(
                &format!("file://{}", spaced.display()).replace(' ', "%20"),
                &roots
            ),
            Some(spaced.clone())
        );
        std::fs::remove_dir(&spaced).unwrap();
    }

    #[test]
    fn local_paths_stay_inside_ost_folders() {
        let base = std::fs::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("ost-link-gate-roots-{}", std::process::id()));
        let root = base.join("ost");
        let outside = base.join("elsewhere");
        std::fs::create_dir_all(root.join("open")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("secret.txt"), b"x").unwrap();
        let roots = [root.clone()];
        // Inside: opens.
        assert_eq!(
            local_path(&root.join("open").display().to_string(), &roots),
            Some(root.join("open"))
        );
        // Outside, through `..`, or through a symlink inside the root: no.
        assert_eq!(
            local_path(&outside.join("secret.txt").display().to_string(), &roots),
            None
        );
        let dotdot = format!("{}/open/../../elsewhere/secret.txt", root.display());
        assert_eq!(local_path(&dotdot, &roots), None);
        std::os::unix::fs::symlink(&outside, root.join("link")).unwrap();
        assert_eq!(
            local_path(&root.join("link/secret.txt").display().to_string(), &roots),
            None
        );
        // A sibling whose name only starts like the root: no.
        std::fs::create_dir_all(base.join("ost-other")).unwrap();
        assert_eq!(
            local_path(&base.join("ost-other").display().to_string(), &roots),
            None
        );
        assert_eq!(local_path("/etc/passwd", &roots), None);
        assert_eq!(local_path("/etc/passwd", &[]), None);
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn downloads_folder_from_user_dirs() {
        let home = Path::new("/home/me");
        let text = "# comment\nXDG_DESKTOP_DIR=\"$HOME/Desktop\"\nXDG_DOWNLOAD_DIR=\"$HOME/Téléchargements\"\n";
        assert_eq!(
            xdg_download_dir(text, home),
            Some(PathBuf::from("/home/me/Téléchargements"))
        );
        assert_eq!(
            xdg_download_dir("XDG_DOWNLOAD_DIR=\"/data/dl\"\n", home),
            Some(PathBuf::from("/data/dl"))
        );
        assert_eq!(xdg_download_dir("XDG_DOWNLOAD_DIR=\"rel\"\n", home), None);
        assert_eq!(xdg_download_dir("", home), None);
    }

    /// QML never hands a link to Qt directly: every one goes through
    /// backend.openExternal (or openLocalPath for OST's own files).
    #[test]
    // A scan of every QML file's source, no unsafe code: hours under Miri.
    #[cfg_attr(miri, ignore = "scans megabytes of QML: hours under Miri")]
    fn qml_opens_links_only_through_the_gate() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("qml");
        let mut checked = 0;
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            if !path.extension().is_some_and(|e| e == "qml" || e == "js") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            for (n, line) in text.lines().enumerate() {
                assert!(
                    !line.contains("openUrlExternally"),
                    "{}:{}: use backend.openExternal",
                    path.display(),
                    n + 1
                );
            }
            checked += 1;
        }
        assert!(checked > 100, "only {checked} QML files found");
    }

    #[test]
    fn hrefs_are_escaped_and_only_for_links_that_open() {
        assert_eq!(
            link_href(" https://example.com/a?b=1&c=2 "),
            "https://example.com/a?b=1&amp;c=2"
        );
        // A selectAction url that tries to close the attribute and add
        // markup (a remote image that loads when the card is only viewed).
        assert_eq!(
            link_href("https://example.com/\"><img src=\"https://evil.example/x.png\">"),
            "https://example.com/&quot;&gt;&lt;img src=&quot;https://evil.example/x.png&quot;&gt;"
        );
        assert_eq!(
            link_href("https://example.com/'x'"),
            "https://example.com/&#39;x&#39;"
        );
        assert_eq!(link_href("mailto:a@example.com"), "mailto:a@example.com");
        assert_eq!(link_href("tel:+15551234567"), "tel:+15551234567");
        for refused in [
            "file:///etc/passwd",
            "smb://attacker.example/share",
            "javascript:alert(1)",
            "\"><img src=x>",
            "",
        ] {
            assert_eq!(link_href(refused), "", "{refused}");
        }
    }

    /// Card markup builds every href from link_href.
    #[test]
    fn card_markup_takes_hrefs_from_the_gate() {
        let qml = |f: &str| {
            std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("qml").join(f))
                .unwrap()
        };
        let card = qml("AdaptiveCard.qml");
        assert!(card.contains("Backends.core.linkHref(String(url))"));
        assert!(card.contains("card.href(r.selectAction.url)"));
        assert!(card.contains("card.href(url)"));
        assert!(!card.contains("r.selectAction.url + "));
        assert!(!card.contains("<a href=\"$2\""));
        let connector = qml("ConnectorCard.qml");
        // (A connector's HTML goes through the engine's sanitizer, whose
        // links are the gate's: see html_sanitizer_links_are_the_gates.)
        assert!(connector.contains("htmlBlocks(Backends.core.safeCardHtml(String(t)))"));
        assert!(!connector.contains("cleanHtml"));
        assert!(qml("AppDetailsDialog.qml").contains("Backends.core.linkHref(String(u))"));
    }

    /// The engine's HTML sanitizer keeps a link exactly when the gate
    /// would open it.
    #[test]
    fn html_sanitizer_links_are_the_gates() {
        for u in [
            "https://example.com/",
            "http://example.com",
            "https://user@host.example/p?q#f",
            "mailto:a@example.com",
            "tel:+15551234567",
            "HTTPS://EXAMPLE.COM/",
            "https://",
            "https:///x",
            "https://exa mple.com/",
            "mailto:",
            "tel:",
            "javascript:alert(1)",
            "java\tscript:alert(1)",
            "file:///etc/passwd",
            "smb://h/s",
            "msteams:/l/chat/x",
            "//example.com/",
            "#top",
            "",
        ] {
            assert_eq!(
                classify(u).is_some(),
                teams_cli::html_safe::link_ok(u),
                "{u:?}"
            );
        }
    }

    #[test]
    fn scheme_handlers_are_read_from_mime_files() {
        let text = "[Default Applications]\nx-scheme-handler/http=firefox.desktop\n\
                    x-scheme-handler/zoommtg=Zoom.desktop\nMimeType=x-scheme-handler/sgnl;\
                    X-Scheme-Handler/Vscode;text/plain;x-scheme-handler/;\n";
        assert_eq!(schemes_in(text), ["http", "zoommtg", "sgnl", "vscode"]);
        let all = desktop_schemes();
        assert!(all.iter().any(|s| s == "file") && all.iter().any(|s| s == "smb"));
        assert!(!all.iter().any(|s| ALLOWED_SCHEMES.contains(&s.as_str())));
    }
}
