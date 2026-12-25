// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The silent sign-in renewal in the default log (TASK-0838): its start and
//! its outcome, once each, at WARN, the level the default log shows (stderr's
//! filter is "warn"; the file keeps INFO). A report of "OST asked me to sign
//! in again" then shows whether a renewal ran and how it ended. No token,
//! account or ID: the reason a renewal didn't renew is the service's error
//! code (the OAuth `error` and an AADSTS number), never the description's
//! text, which carries trace and correlation IDs; and every line still goes
//! through teams_cli::redact as all lines do.

/// Why a renewal started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Why {
    /// The browser sign-in's refresh token ends soon (renewSignInIfDue).
    EndsSoon,
    /// The refresh token was refused (at the start, or by a load).
    Refused,
}

/// What follows a renewal that didn't renew.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Then {
    /// Signed out: the sign-in page.
    SignInPage,
    /// A personal account carries on with its refresh token until it ends.
    KeepsRefreshToken,
    /// Its page never answered (offline, say): the sign-in is kept and the
    /// next ten-minute check tries again (TASK-1123).
    TriesAgain,
}

/// Where a renewal that didn't renew stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
    /// The sign-in's answer in the web view (an error, or no code).
    Answer,
    /// Redeeming the answer's code for tokens.
    Redeem,
}

pub(crate) fn start_line(why: Why) -> &'static str {
    match why {
        Why::EndsSoon => "silent sign-in renewal started (the refresh token ends soon)",
        Why::Refused => "silent sign-in renewal started (the refresh token was refused)",
    }
}

pub(crate) const RENEWED: &str = "silent sign-in renewal: renewed";

/// The outcome line of a renewal that didn't renew; `error` is the error's
/// whole text (`{e:#}`), of which only codes are kept.
pub(crate) fn not_renewed_line(error: &str, stage: Stage, then: Then) -> String {
    not_renewed(&reason(error, stage), then)
}

/// The outcome line of a renewal whose page never answered (TASK-1123):
/// `load_error` is its main frame's failed load, None for the time limit.
pub(crate) fn unanswered_line(load_error: Option<i32>) -> String {
    not_renewed(&unanswered_reason(load_error), Then::TriesAgain)
}

fn not_renewed(reason: &str, then: Then) -> String {
    format!(
        "silent sign-in renewal: not renewed ({reason}); {}",
        match then {
            Then::SignInPage => "the sign-in page next",
            Then::KeepsRefreshToken => "carrying on with the refresh token",
            Then::TriesAgain => "the sign-in kept, tried again at the next check",
        }
    )
}

/// The OAuth error code ("Sign-in failed: <code>…", spa.rs code_from) and
/// the first AADSTS number anywhere in the text; failing both, a fixed
/// phrase for the stage. Nothing else of the text.
pub(crate) fn reason(error: &str, stage: Stage) -> String {
    let code = error
        .find("Sign-in failed: ")
        .map(|i| &error[i + "Sign-in failed: ".len()..])
        .map(|r| {
            r.chars()
                .take_while(|c| c.is_ascii_lowercase() || *c == '_')
                .take(40)
                .collect::<String>()
        })
        .filter(|c| !c.is_empty());
    let aadsts = error.match_indices("AADSTS").find_map(|(i, _)| {
        let digits: String = error[i + 6..]
            .chars()
            .take_while(char::is_ascii_digit)
            .take(8)
            .collect();
        (!digits.is_empty()).then(|| format!("AADSTS{digits}"))
    });
    match (code, aadsts) {
        (Some(c), Some(a)) => format!("{c}, {a}"),
        (Some(c), None) => c,
        (None, Some(a)) => a,
        (None, None) => match stage {
            Stage::Answer if error.contains("doesn't match this sign-in") => {
                "an answer that isn't this sign-in's".into()
            }
            Stage::Answer if error.contains("returned no code") => "no code in the answer".into(),
            Stage::Answer => "the answer couldn't be read".into(),
            Stage::Redeem => "redeeming the code failed".into(),
        },
    }
}

/// The reason of a renewal whose page never answered: its main frame's
/// load failed (Chromium's error number), or it loaded and gave no answer
/// within [`NO_ANSWER_SECS`].
fn unanswered_reason(load_error: Option<i32>) -> String {
    match load_error {
        Some(code) => format!("the sign-in page didn't load: error {code}"),
        None => format!("no answer in {NO_ANSWER_SECS} s"),
    }
}

/// How long a renewal's page may take to answer once it's asked for
/// (TASK-1123); a later answer is ignored.
pub(crate) const NO_ANSWER_SECS: u64 = 60;

/// Where the silent renewal is (TASK-1123): its page open waiting for an
/// answer, its answer being redeemed, or neither. Each start is numbered,
/// so the time limit of an earlier one doesn't end a later one. (Before,
/// only the page's answer ended a renewal: a page that never loaded left it
/// under way until OST restarted, and every later check returned early.)
#[derive(Debug, Default)]
pub(crate) struct Renewal {
    attempt: u64,
    page_open: bool,
    redeeming: bool,
    why: Option<Why>,
}

impl Renewal {
    /// A new attempt, for `why`, unless one is under way: its number.
    pub(crate) fn start(&mut self, why: Why) -> Option<u64> {
        if self.under_way() {
            return None;
        }
        self.attempt += 1;
        self.page_open = true;
        self.why = Some(why);
        Some(self.attempt)
    }
    /// The page answered (its return address): redeemed next. False when
    /// no page waits (an answer after the attempt ended): ignored.
    pub(crate) fn answered(&mut self) -> bool {
        if !self.page_open {
            return false;
        }
        self.page_open = false;
        self.redeeming = true;
        true
    }
    /// The attempt ended with its answer (renewed, or not).
    pub(crate) fn ended(&mut self) {
        self.page_open = false;
        self.redeeming = false;
    }
    /// The page never answered: its load failed (`attempt` None), or the
    /// time limit of `attempt` ran out. The attempt ends, with why it was
    /// started; None when there was nothing to end (answered already, or
    /// an earlier attempt's limit).
    pub(crate) fn unanswered(&mut self, attempt: Option<u64>) -> Option<Why> {
        if !self.page_open || attempt.is_some_and(|a| a != self.attempt) {
            return None;
        }
        self.page_open = false;
        self.why
    }
    pub(crate) fn under_way(&self) -> bool {
        self.page_open || self.redeeming
    }
}

#[cfg(test)]
#[path = "renewal_log_tests.rs"]
mod tests;
