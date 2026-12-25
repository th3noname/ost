// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! What a chat action that fails leaves behind (TASK-1013): what the person
//! typed comes back, or they're told plainly what didn't happen, by name.

/// A chat's rename after its request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RenameAfter {
    /// Saved: the header keeps the new name.
    Saved,
    /// Not saved, the chat still open: the header shows `name` again (when
    /// it still shows the typed one), and the rename box opens again with
    /// `typed`, saying `why`; a box open again with another name being
    /// typed keeps that, and says `named` (which names `typed`).
    BackInBox {
        name: Option<String>,
        typed: String,
        why: String,
        named: String,
    },
    /// Not saved, another chat open by now: its header isn't touched, and
    /// the person is told which name didn't go.
    Told { line: String },
}

/// How a rename of `chat` to `typed` ends, given its request's `result`,
/// the chat open now (`open`) and the name its header shows (`shown`).
/// `back`: the name the service last confirmed, when this rename is the
/// latest of the chat's ([`Confirmed::settled`]); an earlier one failing
/// while a later one is on its way only says so. `cause` words an error
/// (the app's short error: no URL, no id).
pub(crate) fn after_rename(
    chat: &str,
    back: Option<&str>,
    typed: &str,
    open: &str,
    shown: &str,
    result: &anyhow::Result<()>,
    cause: &dyn Fn(&anyhow::Error) -> String,
) -> RenameAfter {
    let Err(e) = result else {
        return RenameAfter::Saved;
    };
    match back {
        Some(back) if open == chat => RenameAfter::BackInBox {
            name: (shown == typed).then(|| back.to_string()),
            typed: typed.to_string(),
            why: told("Couldn't rename the chat", e, cause),
            named: rename_not_saved(typed, e, cause),
        },
        _ => RenameAfter::Told {
            line: rename_not_saved(typed, e, cause),
        },
    }
}

/// The line for a rename to `typed` that wasn't saved, naming the name (in
/// the app language).
pub(crate) fn rename_not_saved(
    typed: &str,
    e: &anyhow::Error,
    cause: &dyn Fn(&anyhow::Error) -> String,
) -> String {
    let action =
        crate::backend::tr("Couldn't rename the chat to \u{201c}%1\u{201d}").replace("%1", typed);
    format!("{action}: {}", cause(e))
}

/// A value shown at once and saved after (a chat's name, Read receipts):
/// the one the service last confirmed (loaded or saved) and the changes
/// made since, so a change that fails goes back to what the service has,
/// never to a value only shown on its way there (TASK-1013).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Confirmed<T> {
    /// The value the service last confirmed.
    value: T,
    /// The change it came from (0, or the changes made by then: loaded).
    at: u64,
    /// The changes made so far.
    made: u64,
    /// The change whose value shows (`at` once one went back).
    shown: u64,
    /// Changes not answered yet.
    waiting: u64,
}

impl<T: Clone> Confirmed<T> {
    /// Loaded: what the service has, shown.
    pub(crate) fn new(value: T) -> Self {
        Confirmed {
            value,
            at: 0,
            made: 0,
            shown: 0,
            waiting: 0,
        }
    }

    /// The service's value, loaded again and shown: it stands over every
    /// change made before.
    pub(crate) fn loaded(&mut self, value: T) {
        self.value = value;
        self.at = self.made;
        self.shown = self.made;
    }

    /// A change shown, its request on its way: its number.
    pub(crate) fn change(&mut self) -> u64 {
        self.made += 1;
        self.shown = self.made;
        self.waiting += 1;
        self.made
    }

    /// Change `n` (to `value`) answered: `saved` or not. What to show now,
    /// if anything: a failed change that still shows goes back to the
    /// confirmed value; a saved one shows when the value showing is older
    /// (a later change failed and went back before this one was saved).
    pub(crate) fn settled(&mut self, n: u64, value: T, saved: bool) -> Option<T> {
        self.waiting = self.waiting.saturating_sub(1);
        if saved {
            if n > self.at {
                self.value = value.clone();
                self.at = n;
            }
            if self.shown < n {
                self.shown = n;
                return Some(value);
            }
            None
        } else if n == self.shown {
            self.shown = self.at;
            Some(self.value.clone())
        } else {
            None
        }
    }

    /// No change on its way.
    pub(crate) fn idle(&self) -> bool {
        self.waiting == 0
    }
}

/// A chat list change shown at once, before its request went (TASK-1013).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shown {
    /// The chat list's Mark as unread (`true`) or Mark as read (`false`).
    ChatUnread(bool),
    /// A message's Mark as unread (its chat shows unread in the list).
    MessageUnread,
    /// The chat list's Hide (`true`) or Unhide (`false`).
    ChatHidden(bool),
}

/// How a list change shown at once (`what`) ends, given its request's
/// `result`: `None` saved, else the line saying which action didn't
/// happen. The list isn't put back from what it showed before (that may
/// be only another change on its way): it is read back from the service.
/// `cause` words an error, as in [`after_rename`].
pub(crate) fn after_shown(
    what: Shown,
    result: &anyhow::Result<()>,
    cause: &dyn Fn(&anyhow::Error) -> String,
) -> Option<String> {
    let Err(e) = result else {
        return None;
    };
    let action = match what {
        Shown::ChatUnread(true) => "Couldn't mark the chat as unread",
        Shown::ChatUnread(false) => "Couldn't mark the chat as read",
        Shown::MessageUnread => "Couldn't mark the message as unread",
        Shown::ChatHidden(true) => "Couldn't hide the chat",
        Shown::ChatHidden(false) => "Couldn't unhide the chat",
    };
    Some(told(action, e, cause))
}

/// The line for an action that didn't happen: the action (in the app
/// language), then why.
pub(crate) fn told(
    action: &str,
    e: &anyhow::Error,
    cause: &dyn Fn(&anyhow::Error) -> String,
) -> String {
    format!("{}: {}", crate::backend::tr(action), cause(e))
}

/// The line for a reaction that wasn't added (`on`) or taken off, from a
/// message or its notification.
pub(crate) fn reaction_not_sent(
    on: bool,
    e: &anyhow::Error,
    cause: &dyn Fn(&anyhow::Error) -> String,
) -> String {
    // A message at the service's size limit takes no more reactions (413):
    // Teams' words for it.
    if format!("{e:#}").contains("HTTP 413") {
        return crate::backend::tr(
            "Current message size limit reached. We can't add any more reactions.",
        );
    }
    let action = if on {
        "Couldn't add your reaction"
    } else {
        "Couldn't remove your reaction"
    };
    told(action, e, cause)
}

/// An action the service refused (throttled, no network, …), for the
/// line that says which (TASK-1013: the busy notice alone never did).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refused<'a> {
    /// A contacts change: its op (contacts_op's, or "delete") and on/off.
    Contact(&'a str, bool),
    /// Mute (`true`) or Unmute a chat.
    ChatMute(bool),
    /// A message request answered: "accept" or "block".
    ChatRequest(&'a str),
    /// A scheduled message's Cancel.
    CancelScheduled,
    /// A channel's Files tab: "upload", "folder" or "delete".
    ChannelFiles(&'a str),
    /// OneDrive's Favorite (`true`) or its removal.
    DriveFavorite(bool),
    /// OneDrive's recycle bin: Restore.
    DriveRestore,
    /// OneDrive's recycle bin: Delete for good.
    DrivePurge,
    /// OneDrive's New folder.
    DriveNewFolder,
    /// OneDrive's Delete.
    DriveDelete,
}

impl Refused<'_> {
    /// The action, as the line starts ("Couldn't …").
    pub(crate) fn action(self) -> &'static str {
        match self {
            Refused::Contact("add" | "edit", _) => "Couldn't save the contact",
            Refused::Contact("delete" | "tflDelete", _) => "Couldn't delete the contact",
            Refused::Contact("favorite", true) => "Couldn't add the contact to favorites",
            Refused::Contact("favorite", false) => "Couldn't remove the contact from favorites",
            Refused::Contact("speedDial", true) => "Couldn't add the contact to speed dial",
            Refused::Contact("speedDial", false) => "Couldn't remove the contact from speed dial",
            Refused::Contact("tflBlock", true) => "Couldn't block the contact",
            Refused::Contact("tflBlock", false) => "Couldn't unblock the contact",
            Refused::Contact("tflForget", _) => "Couldn't remove the contact",
            Refused::Contact("tflAdd", _) => "Couldn't add the contact",
            Refused::Contact("category", true) => "Couldn't add the contact to the category",
            Refused::Contact("category", false) => "Couldn't remove the contact from the category",
            Refused::Contact(..) => "Couldn't change the contact",
            Refused::ChatMute(true) => "Couldn't mute the chat",
            Refused::ChatMute(false) => "Couldn't unmute the chat",
            Refused::ChatRequest("block") => "Couldn't block the message request",
            Refused::ChatRequest(_) => "Couldn't accept the message request",
            Refused::CancelScheduled => "Couldn't cancel the scheduled message",
            Refused::ChannelFiles("upload") => "Couldn't upload the files",
            Refused::ChannelFiles("folder") | Refused::DriveNewFolder => {
                "Couldn't create the folder"
            }
            Refused::ChannelFiles("delete") | Refused::DriveDelete => "Couldn't delete the file",
            Refused::ChannelFiles(_) => "Couldn't change the files",
            Refused::DriveFavorite(true) => "Couldn't add the file to favorites",
            Refused::DriveFavorite(false) => "Couldn't remove the file from favorites",
            Refused::DriveRestore => "Couldn't restore the files",
            Refused::DrivePurge => "Couldn't delete the files for good",
        }
    }

    /// Its line: the action, then why.
    pub(crate) fn line(
        self,
        e: &anyhow::Error,
        cause: &dyn Fn(&anyhow::Error) -> String,
    ) -> String {
        told(self.action(), e, cause)
    }
}

#[cfg(test)]
#[path = "failed_actions_tests.rs"]
mod tests;
