// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

use super::*;

/// The start, once per reason.
#[test]
fn a_renewal_start_names_why() {
    assert_eq!(
        start_line(Why::Refused),
        "silent sign-in renewal started (the refresh token was refused)"
    );
    assert_eq!(
        start_line(Why::EndsSoon),
        "silent sign-in renewal started (the refresh token ends soon)"
    );
}

/// Both outcomes (AC #2): renewed, and not renewed with its reason and what
/// follows. An answer's error keeps its codes and loses the description's
/// text, IDs and all, as Azure AD writes it.
#[test]
fn a_renewal_outcome_is_renewed_or_not_with_codes_only() {
    assert_eq!(RENEWED, "silent sign-in renewal: renewed");
    let azure = "Sign-in failed: interaction_required: AADSTS50058: A silent sign-in request \
                 was sent but no user is signed in. Trace ID: 0b7c2f1e-1a2b-4c3d-9e8f-001122334455 \
                 Correlation ID: 5f4e3d2c-aaaa-bbbb-cccc-0123456789ab Timestamp: 2026-12-15 16:00:27Z";
    let line = not_renewed_line(azure, Stage::Answer, Then::SignInPage);
    assert_eq!(
        line,
        "silent sign-in renewal: not renewed (interaction_required, AADSTS50058); the sign-in page next"
    );
    for leak in [
        "Trace",
        "0b7c2f1e",
        "Correlation",
        "5f4e3d2c",
        "Timestamp",
        "no user",
    ] {
        assert!(!line.contains(leak), "{leak} in {line}");
    }
    assert_eq!(
        not_renewed_line(
            "Sign-in failed: login_required",
            Stage::Answer,
            Then::KeepsRefreshToken
        ),
        "silent sign-in renewal: not renewed (login_required); carrying on with the refresh token"
    );
}

/// Without a code, a fixed phrase per stage: never the error's own words (a
/// redeem error may quote the token endpoint's answer or an address).
#[test]
fn a_reason_without_codes_is_a_fixed_phrase() {
    assert_eq!(
        reason("Sign-in answer doesn't match this sign-in", Stage::Answer),
        "an answer that isn't this sign-in's"
    );
    assert_eq!(
        reason("Sign-in returned no code", Stage::Answer),
        "no code in the answer"
    );
    assert_eq!(
        reason(
            "Unexpected sign-in return address: https://x.example/?u=someone",
            Stage::Answer
        ),
        "the answer couldn't be read"
    );
    assert_eq!(
        reason(
            "error sending request for url (https://login.microsoftonline.com/x/oauth2/v2.0/token)",
            Stage::Redeem
        ),
        "redeeming the code failed"
    );
    assert_eq!(
        reason(
            "token endpoint: invalid_grant: AADSTS70008: The provided authorization code expired",
            Stage::Redeem
        ),
        "AADSTS70008"
    );
    // (A code is only lowercase letters and underscores, at most 40.)
    assert_eq!(
        reason("Sign-in failed: Bad Thing", Stage::Answer),
        "the answer couldn't be read"
    );
    assert_eq!(
        reason(
            &format!("Sign-in failed: {}", "a".repeat(60)),
            Stage::Answer
        )
        .len(),
        40
    );
}

/// The lines go through the log's redaction (teams_cli::redact, as it is)
/// unchanged: nothing in them is taken for a credential or a person, so the
/// default log reads them whole.
#[test]
fn the_lines_pass_the_redaction_whole() {
    let lines = [
        start_line(Why::Refused).to_string(),
        start_line(Why::EndsSoon).to_string(),
        RENEWED.to_string(),
        not_renewed_line(
            "Sign-in failed: interaction_required: AADSTS50058: x",
            Stage::Answer,
            Then::SignInPage,
        ),
        not_renewed_line("x", Stage::Redeem, Then::KeepsRefreshToken),
    ];
    for l in lines {
        assert_eq!(teams_cli::redact::scrub_secrets(&l), l);
        assert_eq!(teams_cli::redact::mask_personal(&l), l);
    }
}

/// The Qt glue logs them at WARN (what the default log shows): the start in
/// renew_sign_in, "renewed" once the tokens are stored, and "not renewed" at
/// both places a silent renewal can stop (its answer, and redeeming it).
#[test]
fn the_glue_logs_them_at_warn() {
    let src: String = include_str!("backend_qobject.rs")
        .split_whitespace()
        .collect();
    let warns = |needle: &str| {
        src.matches(&format!("tracing::warn!(\"{{}}\",{needle}"))
            .count()
    };
    assert_eq!(warns("super::renewal_log::start_line(why)"), 1);
    assert_eq!(warns("super::renewal_log::RENEWED"), 1);
    assert_eq!(warns("super::renewal_log::not_renewed_line("), 2);
    for stage in ["Stage::Answer", "Stage::Redeem"] {
        assert_eq!(src.matches(stage).count(), 1, "{stage}");
    }
}

/// TASK-1123: a renewal whose page never loads ends, and the next check
/// starts one again. (Before, nothing ended it: every later start was
/// refused until OST restarted.)
#[test]
fn a_page_that_doesnt_load_ends_the_renewal_and_the_next_check_starts_again() {
    let mut r = Renewal::default();
    assert_eq!(r.start(Why::EndsSoon), Some(1));
    // (Under way: a second start waits.)
    assert_eq!(r.start(Why::EndsSoon), None);
    assert!(r.under_way());
    // The page's main frame didn't load.
    assert_eq!(r.unanswered(None), Some(Why::EndsSoon));
    assert!(!r.under_way());
    assert_eq!(r.start(Why::EndsSoon), Some(2));
}

/// The time limit ends only its own attempt, only while its page waits: a
/// page that answered is being redeemed (that ends by itself), and an
/// earlier attempt's limit doesn't end a later one. An answer after the
/// end is ignored.
#[test]
fn the_time_limit_ends_only_its_own_unanswered_page() {
    let mut r = Renewal::default();
    let first = r.start(Why::Refused).unwrap();
    assert_eq!(r.unanswered(Some(first)), Some(Why::Refused));
    assert!(!r.answered(), "a late answer is ignored");
    let second = r.start(Why::EndsSoon).unwrap();
    assert_eq!(r.unanswered(Some(first)), None, "the first's limit");
    assert!(r.answered());
    assert_eq!(r.unanswered(Some(second)), None, "being redeemed");
    assert_eq!(r.unanswered(None), None, "a failed load after the answer");
    assert!(r.under_way());
    r.ended();
    assert!(!r.under_way());
    assert_eq!(r.start(Why::EndsSoon), Some(3));
}

/// The unanswered outcome line: why, and that the sign-in stays.
#[test]
fn an_unanswered_renewal_says_why_and_keeps_the_sign_in() {
    assert_eq!(
        unanswered_line(Some(-105)),
        "silent sign-in renewal: not renewed (the sign-in page didn't load: error -105); the sign-in kept, tried again at the next check"
    );
    assert_eq!(
        unanswered_line(None),
        "silent sign-in renewal: not renewed (no answer in 60 s); the sign-in kept, tried again at the next check"
    );
    for l in [unanswered_line(Some(-106)), unanswered_line(None)] {
        assert_eq!(teams_cli::redact::mask_personal(&l), l);
    }
}

/// The glue: the renewal page reports a failed main-frame load (not a
/// replaced navigation's ERR_ABORTED), each start arms its time limit, and
/// an unanswered ending keeps the credentials (no sign-out in it).
#[test]
fn the_glue_ends_an_unanswered_renewal_without_signing_out() {
    let page: String = include_str!("../qml/RenewWeb.qml")
        .split_whitespace()
        .collect();
    assert!(page.contains("info.status===WebEngineView.LoadFailedStatus&&info.errorCode!==-3"));
    assert!(page.contains("view.backend.renewPageFailed(info.errorCode)"));
    let src = include_str!("backend_qobject.rs");
    let body = |name: &str| {
        let from = src.find(&format!("fn {name}(")).unwrap();
        let rest = &src[from..];
        rest[..rest.find("\n    }\n").unwrap()].to_string()
    };
    let start = body("renew_sign_in");
    assert!(start.contains("renewal.start(why)"));
    assert!(start.contains("renewal_unanswered(Some(attempt), None)"));
    let end = body("renewal_unanswered");
    assert!(end.contains("renew_sign_in_pending = None"));
    assert!(end.contains("set_renew_page(QString::default())"));
    for gone in [
        "set_has_credentials",
        "set_signed_in",
        "sign_out",
        "begin_sign_in",
    ] {
        assert!(!end.contains(gone), "{gone} in renewal_unanswered");
    }
}
