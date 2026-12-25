// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The Files domain's decisions, apart from its Qt glue (backend_files.rs),
//! so they're unit-tested.

use std::path::PathBuf;

use serde_json::Value;

/// A drive action's kind: the last part of its op (`"<tag>:<kind>"`, the
/// tag naming the page that asked).
pub(crate) fn op_kind(op: &str) -> &str {
    op.rsplit(':').next().unwrap_or_default()
}

/// A zip download's file name: the one asked for, else the first item's
/// name with `.zip`.
pub(crate) fn zip_name(args: &Value, first_item: &str) -> String {
    args["name"]
        .as_str()
        .filter(|n| !n.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("{first_item}.zip"))
}

/// Where a Save as answer saves: (its folder, the file); None when the
/// path has no folder.
pub(crate) fn save_target(path: &str) -> Option<(PathBuf, PathBuf)> {
    let target = PathBuf::from(path);
    let dir = target.parent()?.to_path_buf();
    Some((dir, target))
}

/// The bytes an upload of `path` sends: a file's size, or every file's in
/// a folder. A path picked or dropped is followed as the upload follows it;
/// inside a folder, symbolic links are skipped as a folder upload skips
/// them (32 folders deep at most).
pub(crate) fn upload_bytes(path: &std::path::Path) -> u64 {
    fn walk(p: &std::path::Path, depth: usize) -> u64 {
        let meta = if depth == 0 {
            std::fs::metadata(p)
        } else {
            std::fs::symlink_metadata(p)
        };
        let Ok(meta) = meta else {
            return 0;
        };
        if meta.is_file() {
            return meta.len();
        }
        if !meta.is_dir() || depth >= 32 {
            return 0;
        }
        std::fs::read_dir(p)
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .map(|e| walk(&e.path(), depth + 1))
                    .sum()
            })
            .unwrap_or(0)
    }
    walk(path, 0)
}

/// Whether Share this file's picks can't be shared to together: Teams'
/// share dialog (chat-app, the quick share's submit) sends to one
/// conversation, and a chat or channel is a pick of its own there (more
/// people go together, to their group chat). The dialog lets nothing else
/// be picked with a chat; this keeps a chat with more from going only to
/// the chat while the rest get nothing.
pub(crate) fn share_targets_refused(targets: &[Value]) -> bool {
    targets.len() > 1 && targets.iter().any(|t| t["kind"] == "chat")
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn op_kind_is_the_last_part() {
        assert_eq!(op_kind("onedrive-1:zip"), "zip");
        assert_eq!(op_kind("a:b:rename_check"), "rename_check");
        assert_eq!(op_kind("delete"), "delete");
        assert_eq!(op_kind(""), "");
        assert_eq!(op_kind("tag:"), "");
    }

    #[test]
    fn zip_named_as_asked_or_after_the_first_item() {
        assert_eq!(zip_name(&json!({ "name": "All.zip" }), "Report"), "All.zip");
        assert_eq!(zip_name(&json!({ "name": "" }), "Report"), "Report.zip");
        assert_eq!(zip_name(&json!({}), "Report"), "Report.zip");
        assert_eq!(zip_name(&json!({ "name": 5 }), "R"), "R.zip");
    }

    #[test]
    fn save_target_is_the_folder_and_the_file() {
        assert_eq!(
            save_target("/home/u/Downloads/a.txt"),
            Some((
                PathBuf::from("/home/u/Downloads"),
                PathBuf::from("/home/u/Downloads/a.txt")
            ))
        );
        assert_eq!(save_target("/"), None);
        assert_eq!(save_target(""), None);
    }

    #[test]
    fn upload_bytes_counts_files_in_folders() {
        let dir = std::env::temp_dir().join(format!("ost-upload-bytes-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("a.txt"), b"12345").unwrap();
        std::fs::write(dir.join("sub").join("b.txt"), b"123").unwrap();
        assert_eq!(super::upload_bytes(&dir.join("a.txt")), 5);
        assert_eq!(super::upload_bytes(&dir), 8);
        assert_eq!(super::upload_bytes(&dir.join("missing")), 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_chat_is_shared_to_by_itself() {
        let chat = json!({ "kind": "chat", "id": "19:a@thread.v2" });
        let channel =
            json!({ "kind": "chat", "id": "19:b@thread.tacv2", "thread_type": "channel" });
        let ann = json!({ "kind": "person", "oid": "a" });
        let ben = json!({ "kind": "person", "oid": "b" });
        let phone = json!({ "kind": "phone", "mri": "4:+15550100" });
        assert!(!share_targets_refused(std::slice::from_ref(&chat)));
        assert!(!share_targets_refused(std::slice::from_ref(&channel)));
        assert!(
            !share_targets_refused(&[ann.clone(), ben.clone(), phone]),
            "people go together"
        );
        assert!(!share_targets_refused(&[]));
        for picks in [
            vec![chat.clone(), channel],
            vec![chat.clone(), ann.clone()],
            vec![ben, chat],
        ] {
            assert!(share_targets_refused(&picks), "{picks:?}");
        }
    }
}
