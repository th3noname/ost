// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The meeting's identity masking (backend_identity_mask.rs).

use super::*;
use serde_json::json;

/// The tests that set the shared masking, one at a time.
static SHARED: std::sync::Mutex<()> = std::sync::Mutex::new(());

const ME: &str = "8:orgid:00000000-0000-0000-0000-00000000000a";
const ANN: &str = "8:orgid:00000000-0000-0000-0000-0000000000a1";
const BOB: &str = "8:orgid:00000000-0000-0000-0000-0000000000b2";
const PRESENTER: &str = "8:orgid:00000000-0000-0000-0000-0000000000c3";
const GONE: &str = "8:orgid:00000000-0000-0000-0000-0000000000d4";
const THREAD: &str = "19:meeting_abc@thread.v2";

fn roster(my_role: &str) -> Vec<Value> {
    vec![
        json!({ "id": ME, "name": "Me Self", "role": my_role }),
        json!({ "id": ANN, "name": "Ann Lee", "role": "attendee", "identity_masked": true }),
        json!({ "id": BOB, "name": "Bob Ray", "role": "attendee", "identity_masked": true, "unmasked_name": "Bob Ray" }),
        json!({ "id": PRESENTER, "name": "Pat Presenter", "role": "presenter" }),
    ]
}

fn mask(active: bool, my_role: &str) -> Mask {
    mask_of(
        active,
        &roster(my_role),
        ME,
        THREAD,
        "Attendee",
        "Attendee (%1)",
    )
}

fn hidden() -> Masked {
    Masked {
        name: "Attendee".into(),
        identity_shown: false,
    }
}

#[test]
fn an_attendee_sees_masked_people_as_attendee_with_no_identity() {
    let m = mask(true, "attendee");
    assert!(m.viewer_attendee);
    assert_eq!(m.hide(ANN), Some(hidden()));
    assert!(m.identity_hidden(ANN));
    // The same person under another prefix (a guest's two identities).
    assert!(m.identity_hidden("8:teamsvisitor:000000000000000000000000000000a1"));
    // The roster gives the real name (a viewer allowed it): "Attendee (name)".
    assert_eq!(
        m.hide(BOB),
        Some(Masked {
            name: "Attendee (Bob Ray)".into(),
            identity_shown: true
        })
    );
    assert!(!m.identity_hidden(BOB));
    // Not masked: as they are. Yourself: always yourself.
    assert_eq!(m.hide(PRESENTER), None);
    assert_eq!(m.hide(ME), None);
    // Someone not in the roster: masked in the meeting's views, but nothing
    // outside them is refused for them.
    assert_eq!(m.hide(GONE), Some(hidden()));
    assert!(!m.identity_hidden(GONE));
    // A token is always hidden.
    assert!(m.identity_hidden(&token(ANN)));
    assert!(Mask::default().identity_hidden(&token(ANN)));
    // Only Ann's real name is taken out of the text (Bob's is shown).
    assert_eq!(m.hidden_names, vec!["Ann Lee".to_string()]);
}

#[test]
fn organizers_and_presenters_keep_people_not_in_the_roster() {
    for role in ["organizer", "presenter", "Coorganizer"] {
        let m = mask(true, role);
        assert!(!m.viewer_attendee, "{role}");
        assert_eq!(m.hide(GONE), None, "{role}");
        assert!(m.hide(ANN).is_some(), "{role}");
    }
}

#[test]
fn nothing_is_masked_when_the_meeting_doesnt_hide_names() {
    let m = mask(false, "attendee");
    assert_eq!(m.hide(ANN), None);
    assert!(!m.identity_hidden(ANN));
    let mut v = json!([{ "sender": "Ann Lee", "sender_mri": ANN, "html": "hi Ann Lee" }]);
    let before = v.clone();
    m.scrub(&mut v, false);
    assert_eq!(v, before);
}

#[test]
fn tokens_are_stable_per_person_and_not_the_identity() {
    assert_eq!(
        token(ANN),
        token("8:teamsvisitor:000000000000000000000000000000A1")
    );
    assert_ne!(token(ANN), token(BOB));
    assert!(token(ANN).starts_with(TOKEN));
    // (A keyed hash: not the identity, nor any part of it long enough to
    // find it by.)
    assert!(!token(ANN).contains(&canon(ANN)[20..]));
}

#[test]
fn chat_messages_mask_each_identity_where_it_is() {
    let m = mask(true, "attendee");
    let mut v = json!([
        { "sender": "Ann Lee", "sender_mri": ANN, "html": "<p>hi</p>",
          "reactions": [{ "key": "like", "users": [{ "mri": ANN, "name": "Ann Lee" }, { "mri": PRESENTER, "name": "Pat Presenter" }] }] },
        // Your own reply quoting Ann: you stay, the quote is masked.
        { "sender": "Me Self", "sender_mri": ME, "mine": true,
          "quote": { "sender_mri": ANN, "sender_name": "Ann Lee", "preview": "hi" } },
        // A presenter mentions Ann and forwards a message of hers.
        { "sender": "Pat Presenter", "sender_mri": PRESENTER,
          "html": "<p>thanks <span class=\"mention\">Ann Lee</span>, and ann lee again; Annabel stays</p>",
          "forward": { "sender_mri": ANN, "sender": "Ann Lee" } },
        // Bob, whose real name the roster gives: named, identity kept.
        { "sender": "Bob Ray", "sender_mri": BOB },
        // Someone who left: masked, and their name goes from the text too.
        { "sender": "Gone Person", "sender_mri": GONE },
        { "event": { "kind": "added", "actor_mri": PRESENTER, "actor": "Pat Presenter", "text": "Pat Presenter added Gone Person" } },
        // A control row as the backend makes it: its actor and targets by
        // MRI, its people with their names.
        { "event": { "kind": "AddMember", "actor": PRESENTER, "targets": [ANN],
                     "people": [{ "mri": PRESENTER, "name": "Pat Presenter" }, { "mri": ANN, "name": "Ann Lee" }] } }
    ]);
    m.scrub(&mut v, false);
    assert_eq!(v[0]["sender"], "Attendee");
    assert_eq!(v[0]["sender_mri"], token(ANN));
    assert_eq!(v[0]["reactions"][0]["users"][0]["name"], "Attendee");
    assert_eq!(v[0]["reactions"][0]["users"][1]["name"], "Pat Presenter");
    assert_eq!(v[1]["sender"], "Me Self");
    assert_eq!(v[1]["sender_mri"], ME);
    assert_eq!(v[1]["quote"]["sender_name"], "Attendee");
    assert_eq!(v[1]["quote"]["sender_mri"], token(ANN));
    assert_eq!(v[2]["sender"], "Pat Presenter");
    assert_eq!(
        v[2]["html"],
        "<p>thanks <span class=\"mention\">Attendee</span>, and Attendee again; Annabel stays</p>"
    );
    assert_eq!(v[2]["forward"]["sender"], "Attendee");
    assert_eq!(v[3]["sender"], "Attendee (Bob Ray)");
    assert_eq!(v[3]["sender_mri"], BOB);
    assert_eq!(v[4]["sender"], "Attendee");
    assert_eq!(v[5]["event"]["text"], "Pat Presenter added Attendee");
    assert_eq!(v[6]["event"]["actor"], PRESENTER);
    assert_eq!(v[6]["event"]["targets"][0], token(ANN));
    assert_eq!(v[6]["event"]["people"][1]["name"], "Attendee");
    // No real name or identity of Ann's (or the absent person's) is left.
    let text = serde_json::to_string(&v).unwrap();
    for leak in ["Ann Lee", "ann lee", "Gone Person", ANN, GONE] {
        assert!(!text.contains(leak), "{leak} in {text}");
    }
}

#[test]
fn the_roster_keeps_ids_and_captions_lose_them() {
    let m = mask(true, "attendee");
    let mut r = Value::Array(roster("attendee"));
    m.scrub(&mut r, true);
    assert_eq!(
        (r[1]["id"].as_str(), r[1]["name"].as_str()),
        (Some(ANN), Some("Attendee"))
    );
    assert_eq!(r[2]["name"], "Attendee (Bob Ray)");
    assert_eq!(r[0]["name"], "Me Self");
    assert_eq!(r[3]["name"], "Pat Presenter");
    let mut c = json!([
        { "userId": ANN, "name": "Ann Lee", "text": "hello Ann Lee" },
        { "userId": ME, "name": "Me Self", "text": "hi" },
    ]);
    m.scrub(&mut c, false);
    assert_eq!(c[0]["userId"], token(ANN));
    assert_eq!(c[0]["name"], "Attendee");
    assert_eq!(c[0]["text"], "hello Attendee");
    assert_eq!(c[1]["name"], "Me Self");
}

#[test]
fn whole_words_only_ignoring_case_and_html_escapes() {
    assert_eq!(
        replace_word("Ann Lee, ANN LEE; Ann Leeds", "Ann Lee", "X"),
        "X, X; Ann Leeds"
    );
    assert_eq!(replace_word("Zoë Ångström!", "zoë ångström", "X"), "X!");
    assert_eq!(replace_word("", "Ann", "X"), "");
    assert_eq!(replace_word("Ann", "", "X"), "Ann");
    let m = mask_of(
        true,
        &[json!({ "id": ANN, "name": "Ann O'Lee", "identity_masked": true })],
        ME,
        THREAD,
        "Attendee",
        "Attendee (%1)",
    );
    let mut v = json!({ "html": "<p>Ann O&#39;Lee</p>" });
    m.scrub(&mut v, false);
    assert_eq!(v["html"], "<p>Attendee</p>");
}

/// A quote back in a compose box (0.6.1's returned message and kept
/// draft) shows its author as the meeting chat allows; another chat's, and
/// no quote, are as they are.
#[test]
fn a_quote_back_in_the_box_is_masked_as_its_chat_is() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    assert!(set(mask(true, "attendee")));
    let quote = json!({ "message_id": "1797900000001", "sender_mri": ANN,
        "sender_name": "Ann Lee", "preview": "Ann Lee's plan" });
    let shown = shown_quote(THREAD, &quote);
    assert_eq!(shown["message_id"], "1797900000001");
    assert!(!shown.to_string().contains("Ann Lee"), "{shown}");
    assert_eq!(shown_quote("19:other@thread.v2", &quote), quote);
    assert_eq!(shown_quote(THREAD, &Value::Null), Value::Null);
    forget();
    assert_eq!(shown_quote(THREAD, &quote), quote);
}

/// An edit that wasn't saved, back in its edit box (edit_draft_json): its
/// quote's author as the meeting chat allows now, even when the draft was
/// kept while it showed more; the rest of the draft as it was kept, the
/// quote's message id kept (Done rebuilds the quote from it). Another
/// chat's draft, and one after the masking ends, are as kept.
/// A message handed back to its box (compose_returned: one that couldn't
/// go, or a scheduled one Teams didn't take): its quote as the meeting
/// chat allows, the rest of its draft as it was; another chat's, and one
/// without a quote, as they are.
#[test]
fn a_message_handed_back_to_its_box_shows_its_quote_as_its_chat_allows() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    let draft = json!({ "html": "<p>as Ann Lee said</p>", "scheduleAt": 1797900000000_i64,
        "quote": { "message_id": "1797900000003", "sender_mri": ANN,
            "sender_name": "Ann Lee", "preview": "Ann Lee's plan" } });
    assert_eq!(shown_draft(THREAD, &draft), draft);
    assert!(set(mask(true, "attendee")));
    let shown = shown_draft(THREAD, &draft);
    assert!(!shown["quote"].to_string().contains("Ann Lee"), "{shown}");
    assert_eq!(shown["quote"]["message_id"], "1797900000003");
    assert_eq!(shown["html"], draft["html"]);
    assert_eq!(shown["scheduleAt"], draft["scheduleAt"]);
    assert_eq!(shown_draft("19:other@thread.v2", &draft), draft);
    let plain = json!({ "html": "<p>hi</p>" });
    assert_eq!(shown_draft(THREAD, &plain), plain);
    forget();
}

#[test]
fn an_edit_draft_back_in_its_box_shows_its_quote_as_its_chat_allows() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    let quote = json!({ "message_id": "1797900000002", "sender_mri": ANN,
        "sender_name": "Ann Lee", "preview": "Ann Lee's plan" });
    let back = crate::edit_drafts::EditBack {
        html: "<p>as Ann Lee said</p>".into(),
        quote: quote.to_string(),
        media: "[]".into(),
        importance: "high".into(),
        extras: "{}".into(),
        session: 0,
    };
    let (other, msg) = ("19:other-edit-mask@thread.v2", "1797900000009");
    crate::edit_drafts::keep(THREAD, msg, back.clone());
    crate::edit_drafts::keep(other, msg, back.clone());
    // Kept before the masking: as kept.
    let kept = |chat: &str| -> Value {
        serde_json::from_str(&crate::edit_drafts::shown_json(chat, msg).unwrap()).unwrap()
    };
    assert_eq!(kept(THREAD)["quote"], quote.to_string());
    // The meeting hides Ann now: her name goes from the quote shown.
    assert!(set(mask(true, "attendee")));
    let d = kept(THREAD);
    let q: Value = serde_json::from_str(d["quote"].as_str().unwrap()).unwrap();
    assert_eq!(q["message_id"], "1797900000002");
    assert!(!q.to_string().contains("Ann Lee"), "{q}");
    assert_eq!(d["html"], back.html);
    assert_eq!(d["importance"], "high");
    assert_eq!(kept(other)["quote"], quote.to_string());
    // (The draft itself is kept as it was.)
    assert_eq!(
        crate::edit_drafts::draft(THREAD, msg).unwrap().quote,
        quote.to_string()
    );
    forget();
    assert_eq!(kept(THREAD)["quote"], quote.to_string());
    crate::edit_drafts::drop_draft(THREAD, msg);
    crate::edit_drafts::drop_draft(other, msg);
    assert!(crate::edit_drafts::shown_json(THREAD, msg).is_none());
}

#[test]
fn the_meeting_chat_keeps_its_masking_after_the_call() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    assert!(for_chat(THREAD).is_none());
    assert!(set(mask(true, "attendee")));
    assert!(!set(mask(true, "attendee")), "unchanged");
    assert!(current().identity_hidden(ANN));
    assert!(for_chat("19:MEETING_abc@thread.v2").is_some());
    assert!(for_chat("19:other@thread.v2").is_none());
    let json = format!(r#"[{{"sender":"Ann Lee","sender_mri":"{ANN}"}}]"#);
    assert!(!scrub_chat_json(THREAD, &json).contains("Ann Lee"));
    assert_eq!(scrub_chat_json("19:other@thread.v2", &json), json);
    assert!(!scrub_call_json(&json, false).contains("Ann Lee"));
    // The call ends: the backend sets the masking off for the next call.
    assert!(set(mask(false, "attendee")));
    assert!(!current().active);
    assert_eq!(scrub_call_json(&json, false), json);
    // Its chat is still masked.
    assert!(!scrub_chat_json(THREAD, &json).contains("Ann Lee"));
    forget();
    assert_eq!(scrub_chat_json(THREAD, &json), json);
}

#[test]
fn identities_compare_by_their_own_part() {
    assert_eq!(canon("8:orgid:AB-cd"), "abcd");
    assert_eq!(canon("8:teamsvisitor:abcd"), "abcd");
    assert_eq!(canon(""), "");
    assert_eq!(canon("plain"), "plain");
    assert_eq!(
        name_keys("sender_mri", false),
        ["sender", "sender_name", "senderName", "senderDisplayName"]
    );
    assert!(name_keys("mri", false).contains(&"name".to_string()));
    assert!(id_key("userId") && id_key("sender_mri") && id_key("id") && !id_key("name"));
}

#[test]
fn people_lists_lose_the_people_whose_identity_is_hidden() {
    let m = mask(true, "attendee");
    let json = format!(
        r#"[{{"mri":"{ANN}","name":"Ann Lee","mail":"ann@contoso.com"}},{{"mri":"{BOB}","name":"Bob Ray","mail":"bob@contoso.com"}},{{"mri":"{ME}","name":"Me Self"}},{{"mri":"{PRESENTER}","name":"Pat Presenter"}}]"#
    );
    let out = people_json(Some(&m), &json);
    assert!(
        !out.contains("Ann Lee") && !out.contains("ann@") && !out.contains(ANN),
        "{out}"
    );
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v.as_array().unwrap().len(), 3);
    assert_eq!(v[0]["name"], "Attendee (Bob Ray)");
    // Grouped lists (the call's invitees and suggestions) too.
    let grouped = format!(
        r#"{{"invited":[{{"id":"{ANN}","name":"Ann Lee"}}],"suggested":[{{"id":"{PRESENTER}","name":"Pat Presenter"}}]}}"#
    );
    let out = people_json(Some(&m), &grouped);
    assert!(!out.contains("Ann Lee"), "{out}");
    assert!(out.contains("Pat Presenter"));
    assert_eq!(people_json(None, &json), json);
    // A hidden person's e-mail is emptied where they are, and taken out of
    // the rest of the text.
    let mut v = json!([{ "sender_mri": ANN, "sender": "Ann Lee", "mail": "ann@contoso.com" }, { "html": "write to ann@contoso.com" }]);
    m.scrub(&mut v, false);
    assert_eq!(v[0]["mail"], "");
    assert_eq!(v[1]["html"], "write to Attendee");
}

#[test]
fn one_person_with_their_text() {
    let m = mask(true, "attendee");
    let (mri, name, text) = person_with(&m, ANN, "Ann Lee", "Ann Lee here");
    assert_eq!(
        (mri, name.as_str(), text.as_str()),
        (token(ANN), "Attendee", "Attendee here")
    );
    let (mri, name, _) = person_with(&m, PRESENTER, "Pat Presenter", "");
    assert_eq!((mri.as_str(), name.as_str()), (PRESENTER, "Pat Presenter"));
    let (mri, name, _) = person_with(&Mask::default(), ANN, "Ann Lee", "");
    assert_eq!((mri.as_str(), name.as_str()), (ANN, "Ann Lee"));
}

#[test]
fn the_prejoin_people_are_masked_when_the_service_masks_any() {
    let info = format!(
        r#"{{"present":2,"people":[{{"id":"{ANN}","name":"Ann Lee","role":"attendee","identity_masked":true}},{{"id":"{PRESENTER}","name":"Pat Presenter","role":"presenter","identity_masked":false}}]}}"#
    );
    let out = scrub_prejoin(&info, ME, "Attendee", "Attendee (%1)");
    assert!(!out.contains("Ann Lee") && !out.contains(ANN), "{out}");
    assert!(out.contains("Pat Presenter"));
    let plain =
        format!(r#"{{"people":[{{"id":"{ANN}","name":"Ann Lee","identity_masked":false}}]}}"#);
    assert_eq!(
        scrub_prejoin(&plain, ME, "Attendee", "Attendee (%1)"),
        plain
    );
    assert_eq!(scrub_prejoin("", ME, "Attendee", "Attendee (%1)"), "");
}

#[test]
fn a_bare_name_shows_only_when_the_roster_shows_it() {
    let m = mask(true, "attendee");
    let mut v = json!([{ "speaker": "Pat Presenter" }, { "speaker": "Someone Else" }, { "speaker": "me self" }, { "speaker": "" }]);
    for e in v.as_array_mut().unwrap() {
        m.bare_name(e, "speaker");
    }
    assert_eq!(
        v,
        json!([{ "speaker": "Pat Presenter" }, { "speaker": "Attendee" }, { "speaker": "me self" }, { "speaker": "" }])
    );
    // An organizer sees them as they are.
    let o = mask(true, "organizer");
    let mut e = json!({ "speaker": "Someone Else" });
    o.bare_name(&mut e, "speaker");
    assert_eq!(e["speaker"], "Someone Else");
}

#[test]
fn the_roster_marks_whose_identity_is_hidden() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    set(mask(true, "attendee"));
    let json = serde_json::to_string(&roster("attendee")).unwrap();
    let v: Value = serde_json::from_str(&scrub_roster(&json)).unwrap();
    assert_eq!(v[1]["identity_hidden"], true);
    assert_eq!(v[1]["id"], ANN);
    assert_eq!(v[1]["name"], "Attendee");
    assert!(v[2].get("identity_hidden").is_none());
    assert!(v[0].get("identity_hidden").is_none());
    forget();
    assert_eq!(scrub_roster(&json), json);
}

/// Every way a view of a meeting gets a person goes through the masking:
/// each property or signal that carries people is set only where the
/// line (or the one before) says how it's masked ("identity_mask"), or to
/// nothing. A new place that sets one fails here until it is masked.
#[test]
fn every_view_that_names_people_is_set_through_the_masking() {
    // Every setter of a property that names people, and every such signal
    // (the audit's lists, below).
    let carriers: Vec<String> = PEOPLE
        .iter()
        .map(|(p, _)| format!("set_{p}("))
        .chain(MASKED_BY_ITS_DATA.iter().map(|p| format!("set_{p}(")))
        .chain(PEOPLE_SIGNALS.iter().map(|s| format!("{s}(")))
        .collect();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut unmasked = Vec::new();
    let mut seen = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if !name.ends_with(".rs") || name.ends_with("_tests.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            let code = line.split("//").next().unwrap_or_default();
            for c in &carriers {
                // The generated setter or signal (a method call), not the
                // module's own masking wrapper (calling::/chat::set_…) or
                // its declaration.
                let Some(at) = code.find(&format!(".{c}")) else {
                    continue;
                };
                if code.contains("fn ")
                    || code[..at].ends_with("calling::")
                    || code[..at].ends_with("chat::")
                {
                    continue;
                }
                seen += 1;
                let empty = [
                    "QString::default()",
                    "QString::from(\"[]\")",
                    "QString::from(\"{}\")",
                ]
                .iter()
                .any(|e| code.contains(e));
                let marked = line.contains("identity_mask")
                    || (i > 0 && lines[i - 1].contains("identity_mask"));
                if !empty && !marked {
                    unmasked.push(format!("{name}:{}: {}", i + 1, line.trim()));
                }
            }
        }
    }
    assert!(
        seen >= carriers.len(),
        "only {seen} places found: the scan is broken"
    );
    assert!(
        unmasked.is_empty(),
        "set without the meeting's masking:\n{}",
        unmasked.join("\n")
    );
}

#[test]
fn addresses_keep_the_names_in_them() {
    let m = mask_of(
        true,
        &[json!({ "id": ANN, "name": "Ann", "identity_masked": true })],
        ME,
        THREAD,
        "Attendee",
        "Attendee (%1)",
    );
    let mut v = json!([{
        "sender": "Pat", "sender_mri": PRESENTER,
        "html": "<p>Ann wrote <a href=\"https://contoso-my.sharepoint.com/personal/ann_contoso_com/report.docx\">ann's report</a>.</p>",
        "text": "Ann, see ann_contoso_com and ann@contoso.com and ann.lee. Thanks Ann.",
        "files": [{ "object_url": "https://contoso-my.sharepoint.com/personal/ann_contoso_com/Documents/report.docx",
                    "title": "Ann report", "share_url": "/personal/ann_contoso_com/x" }],
        "preview": "https://example.com/ann"
    }]);
    m.scrub(&mut v, false);
    assert_eq!(
        v[0]["html"],
        "<p>Attendee wrote <a href=\"https://contoso-my.sharepoint.com/personal/ann_contoso_com/report.docx\">Attendee's report</a>.</p>"
    );
    assert_eq!(
        v[0]["text"],
        "Attendee, see ann_contoso_com and ann@contoso.com and ann.lee. Thanks Attendee."
    );
    assert_eq!(
        v[0]["files"][0]["object_url"],
        "https://contoso-my.sharepoint.com/personal/ann_contoso_com/Documents/report.docx"
    );
    assert_eq!(v[0]["files"][0]["share_url"], "/personal/ann_contoso_com/x");
    assert_eq!(v[0]["files"][0]["title"], "Attendee report");
    assert_eq!(v[0]["preview"], "https://example.com/ann");
    // Text that only starts like an address is text (Codex).
    let mut v = json!([{ "sender": "Pat", "sender_mri": PRESENTER,
        "text": "/ Ann joined", "html": "https://contoso.com said Ann was here" }]);
    m.scrub(&mut v, false);
    assert_eq!(v[0]["text"], "/ Attendee joined");
    assert_eq!(v[0]["html"], "https://contoso.com said Attendee was here");
}

#[test]
fn permitted_names_stay_whole_when_a_hidden_name_is_part_of_them() {
    const SMITH: &str = "8:orgid:00000000-0000-0000-0000-0000000000e5";
    let r = vec![
        json!({ "id": ME, "name": "Me Ann", "role": "attendee" }),
        json!({ "id": ANN, "name": "Ann", "role": "attendee", "identity_masked": true }),
        json!({ "id": SMITH, "name": "Ann Smith", "role": "presenter" }),
    ];
    let m = mask_of(true, &r, ME, THREAD, "Attendee", "Attendee (%1)");
    let mut v = json!([
        { "sender": "Ann Smith", "sender_mri": SMITH, "html": "<p>thanks Ann Smith and Ann</p>" },
        { "sender": "Me Ann", "sender_mri": ME, "mine": true, "text": "hello Ann" },
        { "sender": "Ann", "sender_mri": ANN, "text": "hi" },
    ]);
    m.scrub(&mut v, false);
    assert_eq!(v[0]["sender"], "Ann Smith");
    assert_eq!(v[0]["html"], "<p>thanks Ann Smith and Attendee</p>");
    assert_eq!(v[1]["sender"], "Me Ann");
    assert_eq!(v[1]["text"], "hello Attendee");
    assert_eq!(v[2]["sender"], "Attendee");
    let mut list = json!([{ "id": THREAD, "sender": "Ann Smith", "preview": "Ann said hi" }]);
    m.scrub(&mut list, false);
    assert_eq!(list[0]["sender"], "Ann Smith");
    assert_eq!(list[0]["preview"], "Attendee said hi");
}

#[test]
fn search_hits_are_masked_by_their_chat() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    set(mask(true, "attendee"));
    let json = format!(
        r#"{{"key":"k","hits":[{{"thread":"{THREAD}","sender_mri":"{ANN}","sender_name":"Ann Lee","sender_mail":"ann@contoso.com","text":"Ann Lee here"}},{{"thread":"19:other@thread.v2","sender_mri":"{ANN}","sender_name":"Ann Lee"}}],"page":{{"messages":{{"hits":[{{"conversation":"{THREAD}","sender_name":"Someone Else","text":"hi"}}]}}}}}}"#
    );
    let out: Value = serde_json::from_str(&scrub_hits(&json)).unwrap();
    assert_eq!(out["hits"][0]["sender_name"], "Attendee");
    assert_eq!(out["hits"][0]["sender_mail"], "");
    assert_eq!(out["hits"][0]["sender_mri"], token(ANN));
    assert_eq!(out["hits"][0]["text"], "Attendee here");
    // Another chat's hit is as it was.
    assert_eq!(out["hits"][1]["sender_name"], "Ann Lee");
    // A name with no identity beside it, shown only when the roster does.
    assert_eq!(
        out["page"]["messages"]["hits"][0]["sender_name"],
        "Attendee"
    );
    forget();
    assert_eq!(scrub_hits(&json), json);
}

#[test]
fn kept_masks_are_each_accounts_and_outlast_a_restart() {
    let dir = std::env::temp_dir().join(format!("ost-mask-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("meeting-masks.json");
    // No file yet, or one that isn't ours to read: nothing kept.
    assert!(load_kept(&path, "a").is_empty());
    std::fs::write(&path, b"not json").unwrap();
    assert!(load_kept(&path, "a").is_empty());
    let _ = std::fs::remove_file(&path);

    let ours = HashMap::from([(THREAD.to_ascii_lowercase(), mask(true, "attendee"))]);
    let theirs = HashMap::from([("19:other@thread.v2".to_string(), mask(true, "attendee"))]);
    save_kept(&path, "a", &ours);
    save_kept(&path, "b", &theirs);
    // Read back as a new start would: each account's own, the other's
    // untouched by its save.
    assert_eq!(load_kept(&path, "a"), ours);
    assert_eq!(load_kept(&path, "b"), theirs);
    assert!(load_kept(&path, "c").is_empty());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0, "only the user reads the kept masks");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Restoring a held call drops the other call's meeting capabilities
/// before its thread and roster come back (a meeting's own are restored
/// after, by show_capability): otherwise the outgoing meeting's hidden
/// names would be taken as the restored meeting's, and its chat kept
/// masked for the session.
#[test]
fn a_restored_call_drops_the_other_calls_masking_first() {
    let src = include_str!("call_waiting.rs");
    let start = src.find("fn restore_held_call(").unwrap();
    let body = &src[start..];
    let body = &body[..body.find("\n    }\n").unwrap()];
    let cleared = body.find("set_call_identities_masked(false)").unwrap();
    assert!(cleared < body.find("set_call_thread_id(").unwrap());
    assert!(cleared < body.find("set_call_roster_json(").unwrap());
    assert!(cleared < body.find("set_call_meeting(").unwrap());
    // Not for a 1:1 call alone.
    let before = &body[..cleared];
    let open = before.rfind("if ").map(|i| &before[i..]);
    assert!(
        open.is_none_or(|o| o.matches('{').count() == o.matches('}').count()),
        "the clearing is for every restored call"
    );
}

/// Leaving a meeting for a breakout room (or coming back) clears its
/// roster: a mask made from no roster says nothing about its people or
/// your role, so the one kept for its chat stays (an organizer's chat
/// doesn't turn into an attendee's).
#[test]
fn a_mask_from_no_roster_keeps_the_kept_one() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    let organizer = mask(true, "organizer");
    set(organizer.clone());
    set(mask_of(true, &[], ME, THREAD, "Attendee", "Attendee (%1)"));
    set(mask_of(
        false,
        &[],
        ME,
        "19:meeting_room@thread.v2",
        "Attendee",
        "Attendee (%1)",
    ));
    assert_eq!(for_chat(THREAD), Some(organizer));
    forget();
}

/// The people lists of a meeting chat: each fetch of a chat's members
/// reaches the window through the masking (the main window's
/// show_chat_members, the call's chat members, a window of its own's
/// chatMembers reply). A new fetch fails this until it is masked too.
#[test]
fn every_member_list_fetch_is_masked() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut sites = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if !name.ends_with(".rs") || name.ends_with("_tests.rs") {
            continue;
        }
        let src = std::fs::read_to_string(&path).unwrap();
        for (i, line) in src.lines().enumerate() {
            if line.contains("members_with_presence(")
                && !line.contains("fn members_with_presence(")
            {
                sites.push(format!("{name}:{}", i + 1));
            }
        }
    }
    sites.sort();
    let files: Vec<&str> = sites.iter().map(|s| s.split(':').next().unwrap()).collect();
    assert_eq!(
        files,
        [
            "backend_calling.rs",
            "backend_chat.rs",
            "backend_qobject.rs"
        ],
        "a members fetch was added or moved ({sites:?}): mask it (identity_mask::people_json) and list it here"
    );
    let qobject = std::fs::read_to_string(dir.join("backend_qobject.rs")).unwrap();
    assert!(qobject.contains("let members = kind == \"chatMembers\";"));
    assert!(qobject.contains(
        "identity_mask::members_json(identity_mask::for_chat(thread).as_ref(), &answer)"
    ));
    let calling = std::fs::read_to_string(dir.join("backend_calling.rs")).unwrap();
    let chat = std::fs::read_to_string(dir.join("backend_chat.rs")).unwrap();
    // (The call's chat members go through set_call_chat_members_json and
    // the chat's through members_raw: both masked where they're set.)
    assert!(calling.contains("set_call_chat_members_json("));
    assert!(chat.contains("members_raw"));
}

/// A meeting's policy state goes before reset_meeting_view clears its
/// roster or changes the thread (breakout rooms).
#[test]
fn a_meeting_view_reset_drops_the_policy_state_first() {
    let src = include_str!("backend_calling.rs");
    let start = src.find("fn reset_meeting_view(").unwrap();
    let body = &src[start..];
    let body = &body[..body.find("\n    }\n").unwrap()];
    let reset = body.find("reset_meeting_policy_state();").unwrap();
    assert!(reset < body.find("set_call_roster_json(").unwrap());
    assert!(reset < body.find("set_call_thread_id(").unwrap());
    assert_eq!(body.matches("reset_meeting_policy_state();").count(), 1);
}

/// Yourself alone is a roster: a hidden-name meeting joined while nobody
/// else is there keeps its chat masked after the call (Codex).
#[test]
fn a_meeting_with_only_you_in_it_stays_masked_after_the_call() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    let me_only = vec![json!({ "id": ME, "name": "Me Self", "role": "attendee" })];
    set(mask_of(
        true,
        &me_only,
        ME,
        THREAD,
        "Attendee",
        "Attendee (%1)",
    ));
    set(mask_of(false, &[], ME, "", "Attendee", "Attendee (%1)"));
    let kept = for_chat(THREAD).expect("the meeting's chat stays masked");
    assert!(kept.active && kept.viewer_attendee);
    forget();
}

/// Someone hidden who leaves stays masked: their messages by identity, and
/// their name in what others wrote (Codex).
#[test]
fn a_hidden_person_stays_masked_after_they_leave() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    set(mask(true, "attendee"));
    let without_ann: Vec<Value> = roster("attendee")
        .into_iter()
        .filter(|p| p["id"] != ANN)
        .collect();
    set(mask_of(
        true,
        &without_ann,
        ME,
        THREAD,
        "Attendee",
        "Attendee (%1)",
    ));
    let now = current();
    assert!(now.hidden_names.iter().any(|n| n == "Ann Lee"));
    let mut v = json!([{ "sender_mri": PRESENTER, "sender_name": "Pat Presenter", "text": "Thanks Ann Lee" },
                       { "sender_mri": ANN, "sender_name": "Ann Lee", "text": "bye" }]);
    now.scrub(&mut v, false);
    assert_eq!(v[0]["text"], "Thanks Attendee");
    assert_eq!(v[1]["sender_name"], "Attendee");
    assert_ne!(v[1]["sender_mri"], ANN);
    // And so does the chat kept after the call.
    set(mask_of(false, &[], ME, "", "Attendee", "Attendee (%1)"));
    assert!(
        for_chat(THREAD)
            .unwrap()
            .hidden_names
            .iter()
            .any(|n| n == "Ann Lee")
    );
    forget();
}

/// When a meeting's masking changes, every view of the chats that names
/// people is published again through it, results already loaded among
/// them (Codex): remask_chat_views covers each.
#[test]
fn a_masking_change_republishes_every_chat_view() {
    let src = include_str!("backend_chat.rs");
    let start = src.find("pub(crate) fn remask_chat_views()").unwrap();
    let body = &src[start..];
    let body = &body[..body.find("\n}\n").unwrap()];
    for call in [
        "show_messages(",
        "show_chat_members(",
        "show_activity(",
        "publish_chats(",
        "show_find(",
        "show_search_page(",
        "pinned_banner_json(",
        "show_readers(",
        "refresh_typing(",
        "refresh_thread_windows(",
    ] {
        assert!(
            body.contains(call),
            "remask_chat_views doesn't republish {call}"
        );
    }
}

/// A URL preview's title and description are text: a hidden name in them
/// is masked; its addresses stay as they are (Codex).
#[test]
fn a_url_preview_is_masked_but_its_addresses_kept() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    set(mask(true, "attendee"));
    let mut v = json!([{ "sender_mri": PRESENTER, "sender_name": "Pat Presenter", "text": "see this",
        "url_preview": { "url": "https://contoso.com/ann-lee", "title": "Ann Lee's slides",
                         "description": "Made by Ann Lee", "image_url": "https://contoso.com/Ann Lee.png" } }]);
    current().scrub(&mut v, false);
    let p = &v[0]["url_preview"];
    assert_eq!(p["title"], "Attendee's slides");
    assert_eq!(p["description"], "Made by Attendee");
    assert_eq!(p["url"], "https://contoso.com/ann-lee");
    assert_eq!(p["image_url"], "https://contoso.com/Ann Lee.png");
    forget();
}

// The audit (TASK-0642): every string the backend publishes to QML, and
// every signal, classed as naming a meeting's people or not. A new one
// fails `every_published_string_is_classified` until it is classed; one
// that names people must be set only through the masking (the carriers'
// guard above) and be published again from crate::backend::
// republish_people_views when the masking changes.

/// Properties that can name a meeting's people, each with what publishes
/// it again from republish_people_views.
const PEOPLE: [(&str, &str); 27] = [
    ("messages_json", "show_messages("),
    ("chat_members_json", "show_chat_members("),
    ("calls_json", "shown_calls("),
    ("activity_json", "show_activity("),
    ("chats_json", "publish_chats("),
    ("find_json", "show_find("),
    ("search_page_json", "show_search_page("),
    ("pinned_json", "pinned_banner_json("),
    ("message_readers_json", "show_readers("),
    ("thread_windows_json", "refresh_thread_windows("),
    ("typing_text", "refresh_typing("),
    ("typing_avatar", "refresh_typing("),
    ("typing_avatar_id", "refresh_typing("),
    ("reminders_json", "set_reminders_json("),
    ("call_roster_json", "publish_call_people("),
    ("call_captions_json", "publish_call_people("),
    ("call_transcript_json", "publish_call_people("),
    ("call_chat_members_json", "set_call_chat_members_json("),
    ("call_roster_extras_json", "set_call_roster_extras_json("),
    ("call_lobby_json", "set_call_lobby_json("),
    ("call_content_json", "set_call_content_json("),
    ("chat_live_roster_json", "set_chat_live_roster_json("),
    ("call_recording_tip", "show_recording_indicator("),
    ("call_recording_notice", "show_recording_indicator("),
    ("live_meeting_rosters_json", "meeting_rosters_shown("),
    ("channel_action_result", "set_channel_action_result("),
    ("profile_card_json", "profile_card_shown("),
];

/// Masked from its own data (the service marks whom it masks), so it
/// doesn't change with the masking: the pre-join people.
const MASKED_BY_ITS_DATA: [&str; 1] = ["prejoin_info_json"];

/// Identities without names, kept in the call window by design (it acts
/// on people by id); their photo, card and chat are refused by id
/// (photo_for, request_profile, load_profile_card), and names come from
/// the masked roster.
const IDS_ONLY: [&str; 9] = [
    "call_speaker_mri",
    "call_speakers_json",
    "call_speaking_json",
    "call_share_mri",
    "call_signing_json",
    "call_video_json",
    "call_compliance_json",
    "call_presenting_json",
    "call_peer_id",
];

/// Properties that name no meeting's people: settings, apps, files, your
/// own state, 1:1 and held calls' peers (not a meeting), a meeting's title
/// and organizers (shown as they are), the organizer-only breakout and
/// attendance views, directory and contact searches (nobody's meeting),
/// and toasts and status lines (fixed text). The meeting views use none of
/// the name caches here (`meeting_views_look_up_no_cached_names`).
const NO_PEOPLE: [&str; 155] = [
    "agent_search_json",
    "agent_store_json",
    "app_about_json",
    "app_added_json",
    "app_details_json",
    "app_links_json",
    "app_permissions_json",
    "app_request_json",
    "app_reviews_json",
    "app_similar_json",
    "attach_uploads_json",
    "attendance_json",
    "audio_test_json",
    "buildings_json",
    "calendar_action_from",
    "calendar_json",
    "calendar_windows_json",
    "call_accessibility_json",
    "call_answered_by",
    "call_breakout_all_json",
    "call_breakout_json",
    "call_breakout_room_json",
    "call_breakout_rooms_json",
    "call_captions_language",
    "call_chat_url",
    "call_consult_json",
    "call_controls_json",
    "call_e2ee_numbers",
    "call_end_reason",
    "call_event_json",
    "call_health_json",
    "call_held_call_json",
    "call_held_calls_json",
    "call_held_meeting_json",
    "call_interpreter_json",
    "call_invite_url",
    "call_invites_json",
    "call_language_mismatch",
    "call_lobby_thread",
    "call_meeting_info_json",
    "call_network_strength",
    "call_notes_url",
    "call_options_url",
    "call_park_code",
    "call_peer",
    "call_phone_json",
    "call_privacy_url",
    "call_recap_json",
    "call_recording_state",
    "call_recording_waiting",
    "call_remote_frame",
    "call_share_meeting",
    "call_state",
    "call_stream_json",
    "call_test_report",
    "call_thread_id",
    "call_timer_json",
    "call_toast_json",
    "call_transfer",
    "call_waiting_json",
    "camera",
    "channel_files_json",
    "channel_tab_result",
    "channel_tabs_json",
    "chat_meeting_json",
    "chat_member_counts_json",
    "chat_notes_json",
    "chat_read_to",
    "communities_json",
    "compose_copilot_json",
    "contacts_json",
    "current_chat_id",
    "current_chat_name",
    "custom_emoji_json",
    "custom_emoji_result",
    "ddv_json",
    "device_sign_in_json",
    "downloads_json",
    "drafts_json",
    "drive_filter_people_json",
    "drive_filter_values_json",
    "drive_json",
    "esp_actions_json",
    "find_people_json",
    "folder_limit",
    "folders_json",
    "fun_results_json",
    "global_shortcuts_bound",
    "goto_affinity_json",
    "goto_people_json",
    "live_meetings_json",
    "meeting_breakout_json",
    "meeting_tabs_json",
    "message_action_usage_json",
    "messages_error",
    "mic_device",
    "my_note_json",
    "my_presence_json",
    "my_status_ends",
    "my_work_location",
    "my_work_location_detail",
    "new_chat_people_json",
    "note_people_json",
    "org_name",
    "other_device_call_json",
    "page_link_json",
    "people_json",
    "people_names_json",
    "people_presence_json",
    "permission_apps_json",
    "personal_refused",
    "prejoin_captcha_json",
    "prejoin_event_json",
    "prejoin_phone_json",
    "premium_json",
    "quick_reactions_json",
    "reaction_prefs_result",
    "recent_reactions_json",
    "recognition_json",
    "renew_page",
    "report_result",
    "room_meeting_end",
    "room_name",
    "room_qr",
    "room_remote_json",
    "room_remote_layout",
    "rsvp_flags_json",
    "scheduled_json",
    "search_in_json",
    "settings_error",
    "settings_json",
    "share_state",
    "sign_in_page",
    "source",
    "status_note_result",
    "status_text",
    "store_json",
    "store_page_json",
    "store_search_json",
    "suggest_json",
    "team_tags_json",
    "teams_json",
    "theme_mode",
    "toast_json",
    "transfer_people_json",
    "typing_chats_json",
    "update_json",
    "user_mail",
    "user_mri",
    "user_name",
    "user_oid",
    "voice_isolation_json",
    "voicemail_json",
    "window_scheduled_json",
    "work_location_policy_json",
];

/// Signals that can name a meeting's people: masked where they're emitted.
const PEOPLE_SIGNALS: [&str; 10] = [
    // Suggested replies (one can name someone the meeting hides).
    "smart_replies_ready",
    // An avatar's name looked up by its id (person_name refuses a hidden
    // person's).
    "person_name_ready",
    "chat_bubble",
    // A chat's Shared tab (who shared each item; the name fields' audit).
    "drive_action_done",
    "reaction_users_loaded",
    "screen_control_notice",
    "banner_requested",
    "events_reply",
    "card_invoke_done",
    // A message that couldn't go, back in its box with its quote (0.6.1;
    // shown_quote).
    "compose_returned",
];

/// Signals that name nobody (requests, results, ids, progress).
const NO_PEOPLE_SIGNALS: [&str; 96] = [
    "activate_requested",
    "activity_item_requested",
    "app_host_reply",
    "app_link_card_fetched",
    "avatars_app_ready",
    "better_together_changed",
    "better_together_pair_request",
    "bot_messaging_known",
    "breakout_action_done",
    "breakout_return_waiting",
    "breakout_returned",
    "calendar_action_done",
    "call_action_done",
    "call_notes_reply",
    "call_switched",
    "camera_off_for_call_limit",
    "chat_left",
    "chat_opened",
    "chat_removed",
    "chat_request_answered",
    "clip_rendered",
    "compose_app_reply",
    "compose_copilot_update",
    "content_inking",
    "ctrl_pressed",
    "delete_failed",
    "draft_arrived",
    "drive_upload_progress",
    // An edit that wasn't saved: its chat's and message's ids (its draft,
    // with its quote, is read through edit_draft_json, masked there).
    "edit_not_saved",
    "editor_critiques",
    "editor_settings_changed",
    "face_capture_result",
    "failed",
    "feedback_requested",
    "flash_requested",
    "global_shortcut",
    "group_call_failed",
    "group_chat_created",
    "group_picture_saved",
    "headset_prejoin_mute",
    "headset_teams_button",
    "headset_transfer_prompt",
    "height_changed",
    "hubble_results",
    "loop_host_reply",
    "meeting_action_failed",
    "meeting_copilot_ready",
    "meeting_move_failed",
    "meeting_private_chat_created",
    "meeting_reaction",
    // A meeting title that wasn't saved: its thread's id and the title
    // you typed.
    "meeting_topic_not_saved",
    "music_ready",
    "new_chat_answered",
    "new_chat_refused",
    "open_chat_requested",
    "open_chat_window_requested",
    "open_in_teams_requested",
    "photo_ready",
    "prejoin_requested",
    "profile_requested",
    "quick_message_done",
    // Who reacted couldn't be listed in full: a message's id and a
    // reaction's key (the people loaded came in reaction_users_loaded).
    "reaction_users_incomplete",
    "recorded",
    "recording_consent_asked",
    "recording_consent_failed",
    "reminders_requested",
    // The name you typed for a chat and why it wasn't saved.
    "rename_failed",
    "room_add_result",
    "room_join_refused",
    "room_remote_layout_requested",
    "rtt_input_cleared",
    "save_as_requested",
    "setting_failed",
    "setting_saved",
    "share_done",
    "shared_window_moved",
    "stopped",
    "store_reply",
    "suggested_invoke_done",
    "teams_link_requested",
    "tenant_rooms_ready",
    "thumbnail_ready",
    "translation_languages_ready",
    "tray_quit",
    "tray_show",
    "url_preview_fetched",
    "video_backgrounds_ready",
    "video_clip_ready",
    "video_clip_uploaded",
    "video_filters_ready",
    "video_tenant_backgrounds_ready",
    "visible_changed",
    "voice_capture_result",
    "web_engine_preloaded",
    "width_changed",
    "work_location_banner",
];

#[test]
fn every_published_string_is_classified() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let (mut props, mut signals) = (Vec::new(), Vec::new());
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if !name.ends_with(".rs") || name.ends_with("_tests.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        for part in text.split("#[qproperty(QString, ").skip(1) {
            props.push(part.split([')', ',']).next().unwrap().trim().to_string());
        }
        let lines: Vec<&str> = text.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            if line.trim() != "#[qsignal]" {
                continue;
            }
            let decl = lines[i + 1..].iter().find(|l| l.contains("fn ")).unwrap();
            let f = decl.split("fn ").nth(1).unwrap();
            signals.push(f.split('(').next().unwrap().trim().to_string());
        }
    }
    let classed = |p: &str| {
        PEOPLE.iter().any(|(q, _)| *q == p)
            || MASKED_BY_ITS_DATA.contains(&p)
            || IDS_ONLY.contains(&p)
            || NO_PEOPLE.contains(&p)
    };
    let unclassed: Vec<&String> = props.iter().filter(|p| !classed(p)).collect();
    assert!(
        unclassed.is_empty(),
        "class these properties (PEOPLE or NO_PEOPLE): {unclassed:?}"
    );
    let unclassed: Vec<&String> = signals
        .iter()
        .filter(|s| {
            !PEOPLE_SIGNALS.contains(&s.as_str()) && !NO_PEOPLE_SIGNALS.contains(&s.as_str())
        })
        .collect();
    assert!(unclassed.is_empty(), "class these signals: {unclassed:?}");
    // (And nothing classed that is gone.)
    for (p, _) in PEOPLE {
        assert!(props.iter().any(|q| q == p), "{p} is gone");
    }
}

/// The body of the function starting at `start` in `src` (up to its
/// closing brace at the start of a line).
fn body(src: &str, start: &str) -> String {
    let s = &src[src.find(start).unwrap_or_else(|| panic!("no {start}"))..];
    s[..s.find("\n}\n").unwrap()].to_string()
}

/// Every property that names people is published again when the masking
/// changes: its publisher is reached from crate::backend::
/// republish_people_views (its own body, the call's and the chats').
#[test]
fn every_people_view_is_republished_from_the_one_list() {
    let backend = include_str!("backend.rs");
    let calling = include_str!("backend_calling.rs");
    let chat = include_str!("backend_chat.rs");
    let top = body(backend, "pub(crate) fn republish_people_views()");
    assert!(
        top.contains("calling::republish_call_views()")
            && top.contains("chat::remask_chat_views()")
    );
    let all = top
        + &body(calling, "pub(crate) fn republish_call_views()")
        + &body(chat, "pub(crate) fn remask_chat_views()");
    for (p, publisher) in PEOPLE {
        assert!(
            all.contains(publisher),
            "{p}: {publisher} isn't reached from republish_people_views"
        );
    }
    // The masking's only trigger for it.
    assert!(
        body(calling, "pub(crate) fn remask_call_views()")
            .contains("crate::backend::republish_people_views()")
    );
}

/// The meeting views look up no name or photo in a cache by MRI that the
/// masking doesn't reach: the people name caches (peopleNamesJson,
/// resolveNames) and the directory and contact lists aren't read there;
/// their photos and cards go through photo_for, request_profile and
/// load_profile_card, which refuse a hidden person.
#[test]
fn meeting_views_look_up_no_cached_names() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("qml");
    let views = [
        "CallWindow.qml",
        "MeetingTile.qml",
        "PeoplePane.qml",
        "CaptionsWindow.qml",
        "TranscriptPane.qml",
        "VideoTileMenu.qml",
        "PreJoin.qml",
        "BreakoutRoomsPane.qml",
        "ChatBubble.qml",
        "Conversation.qml",
        "MessageHost.qml",
    ];
    for v in views {
        let text = std::fs::read_to_string(dir.join(v)).unwrap();
        for cache in [
            "peopleNamesJson",
            "resolveNames(",
            "contactsJson",
            "findPeopleJson",
            "gotoPeopleJson",
            "newChatPeopleJson",
            "notePeopleJson",
        ] {
            assert!(
                !text.contains(cache),
                "{v} reads {cache}: a hidden person could be named through it"
            );
        }
    }
}

/// What is sent or saved about a message is built in the backend from the
/// stored message, by its id, never from what a masked view hands back
/// (Codex): no invokable takes a message, a quote, an author or a sender
/// as QML has it, but copy_message_link, whose label goes only to your
/// clipboard (as the view shows it, masked). Reply with quote and removing
/// a link preview take the message's id.
#[test]
fn nothing_sent_or_saved_takes_a_masked_view() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut offending = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if !name.ends_with(".rs") || name.ends_with("_tests.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            if line.trim() != "#[qinvokable]" {
                continue;
            }
            // The declaration, up to its closing parenthesis.
            let decl: String = lines[i + 1..]
                .iter()
                .take_while(|l| !l.trim_start().starts_with("#["))
                .copied()
                .collect::<Vec<_>>()
                .join(" ");
            let decl = decl.split(';').next().unwrap_or_default();
            let Some(fname) = decl.split("fn ").nth(1).and_then(|f| f.split('(').next()) else {
                continue;
            };
            let params = decl.split_once('(').map(|(_, p)| p).unwrap_or_default();
            let names: Vec<&str> = params
                .split(',')
                .filter_map(|p| p.split(':').next())
                .map(str::trim)
                .collect();
            // (A compose box's quote_json is only ever read through
            // quote_from_view, below.)
            let shaped = |p: &str| {
                matches!(p, "message_json" | "msg_json" | "messages_json")
                    || p.starts_with("sender")
                    || p.starts_with("author")
            };
            if names.iter().any(|p| shaped(p)) && fname.trim() != "copy_message_link" {
                offending.push(format!("{name}: {}", fname.trim()));
            }
        }
    }
    assert!(
        offending.is_empty(),
        "these take a message as the view shows it; take its id and build from stored_message: {offending:?}"
    );
    let chat = include_str!("backend_chat.rs");
    assert!(
        chat.contains("fn set_reply_quote(self: Pin<&mut ChatBackend>, message_id: &QString);")
    );
    assert!(
        chat.contains("fn remove_url_preview(self: Pin<&mut ChatBackend>, message_id: &QString);")
    );
    let quote = &chat[chat.find("pub fn set_reply_quote(").unwrap()..];
    assert!(
        quote[..quote.find("\n    }\n").unwrap()]
            .contains("self.stored_message(&self.rust().current_chat_id.to_string(), &id)")
    );
    // Every quote a compose box hands back is rebuilt from the stored
    // message by its id: read in one place only.
    assert_eq!(
        chat.matches("serde_json::from_str(&quote_json.to_string())")
            .count(),
        1
    );
    let rebuild = &chat[chat.find("pub(super) fn quote_from_view(").unwrap()..];
    let rebuild = &rebuild[..rebuild.find("\n    }\n").unwrap()];
    assert!(rebuild.contains("serde_json::from_str(&quote_json.to_string())"));
    assert!(rebuild.contains("self.stored_message(chat, &view.message_id)"));
    assert!(!chat.contains("quote: quote_json.to_string()"));
}

/// Your own message's edit source isn't masked: an edit starts from it
/// and is saved for everyone (Codex); what is shown of it is.
#[test]
fn your_own_messages_edit_source_stays_as_you_wrote_it() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    set(mask(true, "attendee"));
    let mut v = json!([{ "sender_mri": ME, "sender_name": "Me Self", "mine": true,
        "html": "<p>Thanks Ann Lee</p>", "edit_html": "Thanks Ann Lee" },
        { "sender_mri": PRESENTER, "sender_name": "Pat Presenter",
        "html": "<p>Hi Ann Lee</p>", "edit_html": "Hi Ann Lee" }]);
    current().scrub(&mut v, false);
    assert_eq!(v[0]["html"], "<p>Thanks Attendee</p>");
    assert_eq!(v[0]["edit_html"], "Thanks Ann Lee");
    // (Someone else's isn't yours to edit: masked like the rest.)
    assert_eq!(v[1]["edit_html"], "Hi Attendee");
    forget();
}

/// A hidden name split by markup or written with entities is masked in
/// the text as shown: "Ann&nbsp;Lee", and a mention per word (Codex).
#[test]
fn a_hidden_name_across_tags_and_entities_is_masked() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    set(mask(true, "attendee"));
    let mut v = json!([{ "sender_mri": PRESENTER, "sender_name": "Pat Presenter",
        "html": "<p>Thanks Ann&nbsp;Lee and <span itemtype=\"http://schema.skype.com/Mention\">Ann</span>&nbsp;<span itemtype=\"http://schema.skype.com/Mention\">Lee</span>, see <a href=\"https://contoso.com/ann-lee\">this</a></p>" }]);
    current().scrub(&mut v, false);
    let html = v[0]["html"].as_str().unwrap();
    // (The shown text: tags left out; the link's address keeps its name.)
    let shown: String = html
        .split('<')
        .map(|p| p.split_once('>').map_or(p, |(_, t)| t))
        .collect();
    assert!(!shown.contains("Ann") && !shown.contains("Lee"), "{html}");
    assert!(html.contains("Thanks Attendee and "), "{html}");
    assert!(
        html.contains("href=\"https://contoso.com/ann-lee\""),
        "{html}"
    );
    // Any character reference, numeric or named, and a character drawn as
    // nothing inside the name (Codex).
    for written in [
        "A&#110;n Lee",
        "&#x41;nn&#32;Lee",
        "&#65nn L&#101;e",
        "An&shy;n Lee",
        "Ann\u{200b} Lee",
        "<b>A</b>&#x6e;&#X6E;&nbsp;Lee",
    ] {
        let mut v = json!([{ "sender_mri": PRESENTER, "sender_name": "Pat Presenter",
            "html": format!("<p>Thanks {written}!</p>") }]);
        current().scrub(&mut v, false);
        let html = v[0]["html"].as_str().unwrap();
        let shown: String = html
            .split('<')
            .map(|p| p.split_once('>').map_or(p, |(_, t)| t))
            .collect();
        assert!(shown.starts_with("Thanks Attendee"), "{written}: {html}");
        assert!(
            !shown.contains("Lee") && !shown.contains("&#"),
            "{written}: {html}"
        );
    }
    forget();
}

/// A move between meetings that falls back to the meeting it left shows
/// that meeting's compliance recorders again (reset_meeting_view cleared
/// them; Codex): the undo keeps them and both ways back restore them.
#[test]
fn a_failed_room_move_keeps_the_meetings_recorders() {
    let calling = include_str!("backend_calling.rs");
    assert!(calling.contains("compliance_json: calling::call_compliance_json().clone(),"));
    assert_eq!(
        calling
            .matches("calling::set_call_compliance_json(back.compliance_json.clone());")
            .count(),
        2
    );
}

/// A profile card open or loading for someone a meeting then hides shows
/// only that their identity is hidden, and so does its answer when it
/// comes in after (Codex).
#[test]
fn a_profile_card_goes_when_its_person_becomes_hidden() {
    use crate::backend::{PROFILE_CARD_GENERATION, profile_card_answer, profile_card_shown};
    use std::sync::atomic::Ordering;
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    let open =
        json!({ "id": "a1", "for": ANN, "displayName": "Ann Lee", "mail": "ann@contoso.com" })
            .to_string();
    assert_eq!(profile_card_shown(&open), None);
    set(mask(true, "attendee"));
    let shown: Value = serde_json::from_str(&profile_card_shown(&open).unwrap()).unwrap();
    assert_eq!(shown, json!({ "id": "", "for": ANN, "masked": true }));
    let loading = json!({ "id": "a1", "for": ANN, "loading": true }).to_string();
    assert!(profile_card_shown(&loading).is_some());
    // Already the hidden card, or someone not hidden: as it is.
    assert_eq!(profile_card_shown(&shown.to_string()), None);
    let pat = json!({ "id": "c3", "for": PRESENTER, "displayName": "Pat Presenter" }).to_string();
    assert_eq!(profile_card_shown(&pat), None);
    // The answer to a card asked for before the masking began (other
    // tests move the shared generation: asked again until it's current).
    let answer = (0..100)
        .find_map(|_| {
            let g = PROFILE_CARD_GENERATION.load(Ordering::SeqCst);
            profile_card_answer(Ok(json!({ "displayName": "Ann Lee" })), "a1", ANN, g)
        })
        .unwrap();
    assert_eq!(answer, json!({ "id": "", "for": ANN, "masked": true }));
    forget();
}

/// The activity feed and Read by are kept as fetched and published from
/// that, masked as their meeting allows when shown: a masking change
/// republishes them either way (someone promoted sees them unmasked), and
/// a Read by fetched before the masking began is masked when it arrives
/// (Codex).
#[test]
fn activity_and_readers_are_published_from_what_was_fetched() {
    let src = include_str!("backend_chat.rs");
    assert!(
        !src.contains("rust().activity_json"),
        "the activity is edited from activity_raw, never from its masked view"
    );
    let start = src.find("pub(crate) fn remask_chat_views()").unwrap();
    let body = &src[start..];
    let body = &body[..body.find("\n}\n").unwrap()];
    assert!(body.contains("rust().activity_raw") && body.contains("rust().readers_raw"));
    // Read by is masked in the Qt thread, through show_readers only.
    assert_eq!(src.matches("set_message_readers_json(").count(), 1);
    assert!(src.contains("qt.queue(move |mut this| this.as_mut().show_readers("));
}

/// A recording notice still showing names whom the policy records as the
/// roster names them now, so a masking change renames them there too
/// (Codex): the started notice keeps no text of its own.
#[test]
fn the_recording_notice_names_people_as_the_roster_does_now() {
    let qml = include_str!("../qml/CallWindow.qml");
    assert!(qml.contains("text: win.complianceAlertText"));
    assert!(qml.contains("complianceAlert.started ? (compliance ? complianceText(compliance)"));
    assert!(!qml.contains("text: complianceText(compliance) }"));
}

/// A card's action and input values go to the bot as the bot sent them,
/// not as the masked view shows them (Codex). The values a card sends but
/// never draws (an action's data, choice values, a toggle's values) aren't
/// masked, so two hidden people's choices stay distinct; the action QML
/// hands back is matched whole to the stored message's own; an input's
/// shown default maps back only through that input, and free text that
/// reads like the mask is left as typed.
#[test]
fn card_actions_go_as_the_bot_sent_them() {
    use crate::backend::chat::{card_pairs, card_restored};
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    set(mask(true, "attendee"));
    let raw = json!([{ "id": "1", "sender_mri": "28:bot", "cards": [{ "content": {
        "type": "AdaptiveCard",
        "body": [{ "type": "Input.ChoiceSet", "id": "who", "isMultiSelect": true, "choices": [
            { "title": "Ann Lee", "value": ANN }, { "title": "Pat Presenter", "value": PRESENTER },
            { "title": "Bob Ray", "value": BOB } ] },
            { "type": "Input.ChoiceSet", "id": "byname", "choices": [
            { "title": "Ann Lee", "value": "Ann Lee" }, { "title": "Bob Ray", "value": "Bob Ray" } ] },
            { "type": "Input.Toggle", "id": "tell", "title": "Tell Ann Lee", "value": "Ann Lee", "valueOn": "Ann Lee", "valueOff": BOB },
            { "type": "Input.Text", "id": "note", "value": "for Ann Lee" }],
        "actions": [{ "type": "Action.Submit", "title": "Assign to Ann Lee",
            "data": { "assignee": ANN, "note": "for Ann Lee" } }] } }] }]);
    let masked: Value = serde_json::from_str(&scrub_chat_json(THREAD, &raw.to_string())).unwrap();
    let shown = &masked[0]["cards"][0]["content"];
    // What is drawn is masked; what is only sent is as the bot sent it.
    assert_eq!(shown["actions"][0]["title"], "Assign to Attendee");
    assert_eq!(shown["body"][0]["choices"][0]["title"], "Attendee");
    assert_eq!(shown["body"][2]["title"], "Tell Attendee");
    assert_eq!(shown["body"][3]["value"], "for Attendee");
    assert_eq!(
        shown["actions"][0]["data"],
        raw[0]["cards"][0]["content"]["actions"][0]["data"]
    );
    assert_eq!(shown["body"][0]["choices"][0]["value"], ANN);
    assert_eq!(shown["body"][1]["choices"][1]["value"], "Bob Ray");
    assert_eq!(shown["body"][2]["valueOn"], "Ann Lee");
    // (A toggle's own value too: its checked state compares it to valueOn.)
    assert_eq!(shown["body"][2]["value"], shown["body"][2]["valueOn"]);
    let pairs = card_pairs(&raw[0], &masked[0]);
    let (action, inputs) = card_restored(
        &pairs,
        shown["actions"][0].clone(),
        json!({ "who": format!("{ANN},{PRESENTER}"), "byname": "Bob Ray",
                "note": "for Attendee", "typed": "Attendee" }),
    );
    assert_eq!(action, raw[0]["cards"][0]["content"]["actions"][0]);
    assert_eq!(inputs["who"], format!("{ANN},{PRESENTER}"));
    // The second hidden person's choice stays theirs.
    assert_eq!(inputs["byname"], "Bob Ray");
    // The default left as shown maps back; free text stays as typed.
    assert_eq!(inputs["note"], "for Ann Lee");
    assert_eq!(inputs["typed"], "Attendee");
    // An action that isn't in the stored card goes as given.
    let other = json!({ "type": "Action.Execute", "verb": "refresh" });
    assert_eq!(card_restored(&pairs, other.clone(), json!({})).0, other);
    // A suggested action's value, kept as its JSON text, is matched as
    // that text (suggested_invoke reads it after; Codex).
    let raw = json!([{ "id": "2", "sender_mri": "28:bot", "suggested": [{ "title": "Assign", "kind": "invoke", "name": "assign",
        "value": "{\"assignee\":\"Ann Lee\"}" }] }]);
    let masked: Value = serde_json::from_str(&scrub_chat_json(THREAD, &raw.to_string())).unwrap();
    let shown = masked[0]["suggested"][0]["value"].clone();
    assert!(!shown.as_str().unwrap().contains("Ann Lee"));
    let pairs = card_pairs(&raw[0], &masked[0]);
    assert_eq!(
        card_restored(&pairs, shown, json!({})).0,
        raw[0]["suggested"][0]["value"]
    );
    forget();
}

/// Every invokable that sends a card action or a suggested action's value
/// rebuilds it from the stored message first (Codex).
#[test]
fn card_invokes_send_what_the_bot_sent() {
    let src = include_str!("backend_chat.rs");
    for f in ["pub fn card_invoke(", "pub fn suggested_invoke("] {
        let at = src.find(f).unwrap();
        let body = &src[at..];
        let body = &body[..body.find("\n    }\n").unwrap()];
        assert!(
            body.contains("self.card_from_store("),
            "{f} sends the view's card"
        );
    }
}

/// The Live meetings dialog's people are masked as they are published, in
/// the Qt thread, by the masking in force then: a roster queued before a
/// masking change can't show the people it hides now (Codex).
#[test]
fn live_meeting_rosters_are_masked_as_published() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    let raw = json!({ THREAD: [{ "id": ANN, "name": "Ann Lee" }, { "id": PRESENTER, "name": "Pat Presenter" }] })
        .to_string();
    // Queued before the meeting hid names, published after.
    set(mask(true, "attendee"));
    let shown = crate::backend::meeting_rosters_shown(&raw);
    assert!(
        !shown.contains("Ann Lee") && !shown.contains(ANN),
        "{shown}"
    );
    assert!(shown.contains("Pat Presenter"));
    forget();
    assert!(crate::backend::meeting_rosters_shown(&raw).contains("Ann Lee"));
    assert_eq!(crate::backend::meeting_rosters_shown("nonsense"), "{}");
    // Every publisher masks in its Qt callback, never before queuing.
    for (file, src) in [
        ("backend.rs", include_str!("backend.rs")),
        ("backend_calendar.rs", include_str!("backend_calendar.rs")),
    ] {
        for (at, _) in src.match_indices("set_live_meeting_rosters_json(") {
            let before = &src[at.saturating_sub(260)..at];
            if before.contains("fn ")
                || before.ends_with("#[qproperty(QString, live_meeting_rosters_json)]")
            {
                continue;
            }
            let queued = before.rfind(".queue(move |").expect(file);
            let call = &src[at..at + 120];
            assert!(
                before[queued..].contains("meeting_rosters_shown(&out)")
                    || call.contains("meeting_rosters_shown(&out)"),
                "{file}: {call}"
            );
        }
    }
    let src = include_str!("backend.rs");
    let at = src.find("fn meeting_rosters_json(").unwrap();
    let body = &src[at..];
    let body = &body[..body.find("\n}\n").unwrap()];
    assert!(
        !body.contains("identity_mask::"),
        "masked before it's queued"
    );
}

/// A card the bot replaced is restored from the version the view shows:
/// an input both versions have maps back to the shown one's value, not to
/// an earlier version's (two hidden names both drawn "Attendee"; Codex).
#[test]
fn card_inputs_come_back_from_the_version_shown() {
    use crate::backend::chat::{card_pairs, card_restored};
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    let mut people = roster("attendee");
    people.push(
        json!({ "id": GONE, "name": "Bo Smith", "role": "attendee", "identity_masked": true }),
    );
    set(mask_of(
        true,
        &people,
        ME,
        THREAD,
        "Attendee",
        "Attendee (%1)",
    ));
    let card = |who: &str| {
        json!({ "kind": "card", "card": { "type": "AdaptiveCard",
            "body": [{ "type": "Input.Text", "id": "assignee", "value": who }],
            "actions": [{ "type": "Action.Submit", "title": "Save" }] } })
    };
    let (first, second) = (card("Ann Lee"), card("Bo Smith"));
    let masked = |v: &Value| -> Value {
        serde_json::from_str(&scrub_chat_json(THREAD, &v.to_string())).unwrap()
    };
    assert_eq!(masked(&first), masked(&second), "both drawn the same");
    let untouched = json!({ "assignee": "Attendee" });
    let action = masked(&second)["card"]["actions"][0].clone();
    // The shown version alone: its own hidden name.
    let shown = card_pairs(&second, &masked(&second));
    assert_eq!(
        card_restored(&shown, action.clone(), untouched.clone()).1["assignee"],
        "Bo Smith"
    );
    // (Every version, the first first, would send the first one's.)
    let mut all = card_pairs(&first, &masked(&first));
    all.extend(shown);
    assert_eq!(
        card_restored(&all, action, untouched).1["assignee"],
        "Ann Lee"
    );
    forget();
    // The backend keeps the version each view shows, takes inputs from it
    // alone, and lets it go when the masking changes (as QML does).
    let src = include_str!("backend_chat.rs");
    let at = src.find("pub fn card_invoke(").unwrap();
    let invoke = &src[at..at + 9000];
    assert!(invoke.contains("let shown_key = card_shown_key(&op);"));
    assert!(invoke.contains("self.card_from_store(&target, Some(&shown_key), action, inputs)"));
    assert!(
        invoke.contains(".card_shown\n                        .insert(shown_key, value.clone())")
    );
    let at = src.find("    fn card_from_store(").unwrap();
    let body = &src[at..at + 2500];
    assert!(body.contains("return card_restored(&reply_pairs(reply), action, inputs);"));
    let at = src.find("pub(crate) fn remask_chat_views()").unwrap();
    let remask = &src[at..];
    let remask = &remask[..remask.find("\n}\n").unwrap()];
    assert!(remask.contains("card_shown.clear()"));
    // (The cards' actions live in BotCardActions, every view's: Conversation,
    // posts, Discover.)
    let qml = include_str!("../qml/BotCardActions.qml");
    let at = qml.find("function onMaskingGenerationChanged()").unwrap();
    assert!(qml[at..at + 300].contains("root.cardOverrides = ({})"));
    assert!(qml.contains("if (req && req.seq <= root.maskedBefore) return"));
}

/// The main meeting a breakout room returns to through its lobby keeps the
/// recorders' changes sent while we wait, as a preheated call does, so the
/// call let in shows them (Codex): every event of the waiting call goes
/// through note_compliance before admission.
#[test]
fn a_lobby_return_keeps_the_recorders_changes() {
    let src = include_str!("backend.rs");
    let at = src.find("if let Some((pending, _, _)) = slot").unwrap();
    let branch = &src[at..];
    let branch = &branch[..branch.find("lobby_admission(json)").unwrap()];
    assert!(branch.contains("pending.note_compliance(&v)"));
}

/// What is rebuilt from a stored message is looked up in its own chat only
/// (the open chat's messages when it is the open one, else that chat's
/// timeline): ids are arrival times, not unique across chats (Codex).
#[test]
fn stored_messages_are_looked_up_in_their_own_chat() {
    let src = include_str!("backend_chat.rs");
    let at = src.find("fn chat_messages(").unwrap();
    let body = &src[at..];
    let body = &body[..body.find("\n    }\n").unwrap()];
    assert!(body.contains("current_chat_id.to_string() == chat"));
    assert!(body.contains("self.chat_timeline_keys(chat)"));
    assert!(
        !body.contains(".values()"),
        "chat_messages searches every chat"
    );
    let at = src.find("fn chat_timeline_keys(").unwrap();
    let keys = &src[at..];
    let keys = &keys[..keys.find("\n    }\n").unwrap()];
    assert!(
        keys.contains("format!(\"win:{chat}\")"),
        "a pop-out's timeline"
    );
    // A card's own inputs are found in the same timelines, a pop-out's
    // included (Codex).
    let at = src.find("    fn card_from_store(").unwrap();
    let body = &src[at..];
    let body = &body[..body.find("\n    }\n").unwrap()];
    assert!(body.contains("self.chat_timeline_keys(chat)"));
    assert!(!body.contains("timelines.get(chat)"));
    let at = src.find("pub(super) fn stored_message(").unwrap();
    assert!(src[at..at + 300].contains("self.chat_messages(chat)"));
    // Every quote rebuild names its chat.
    assert!(!src.contains("quote_from_view(quote_json)"));
}

/// Immersive Reader copies a message's sender and text: a masking change
/// closes it and drops a launch still waiting for its token, so it never
/// shows or opens names from before (Codex).
#[test]
fn immersive_reader_lets_go_when_the_masking_changes() {
    let host = include_str!("../qml/MessageHost.qml");
    let at = host.find("onMaskingGenerationChanged: {").unwrap();
    let handler = &host[at..];
    let handler = &handler[..handler.find("\n    }\n").unwrap()];
    assert!(handler.contains("immersiveReaderObj.invalidate()"));
    let reader = include_str!("../qml/ImmersiveReader.qml");
    assert!(reader.contains("function invalidate()"));
    assert!(reader.contains("root.state_ !== \"token\") return"));
}

/// More views rebuilt from what was fetched, or let go, when the masking
/// changes or begins mid-request (Codex): Find and search pages append to
/// the results as fetched; a group banner is masked as it is shown (its
/// sender's short name is looked up first); Remove preview finds the
/// message in the chat it shows in; a quote whose source isn't loaded is
/// kept as the stored reply quotes it; a pending quote and an open recap
/// follow the masking.
#[test]
fn more_views_follow_the_masking() {
    let src = include_str!("backend_chat.rs");
    assert!(!src.contains("rust().find_json") && !src.contains("rust().search_page_json"));
    let at = src
        .find("let short = sender_short_name(&mri, &display).await;")
        .unwrap();
    assert!(
        src[at..at + 1200]
            .contains("identity_mask::person_in_chat(&conv, &raw_mri, &display, &preview)")
    );
    let at = src.find("pub fn remove_url_preview(").unwrap();
    assert!(src[at..at + 900].contains("self.chat_of(&id)"));
    let at = src.find("pub(super) fn quote_from_view(").unwrap();
    assert!(
        src[at..at + 1600]
            .contains(".find_map(|m| m.quote.filter(|q| q.message_id == view.message_id))")
    );
    let qml = include_str!("../qml/Conversation.qml");
    let at = qml.find("function onMaskingGenerationChanged()").unwrap();
    let handler = &qml[at..at + 900];
    assert!(handler.contains("root.quoting") && handler.contains("reloadForMasking()"));
    // Every recap window open, not only the last one (Codex).
    assert!(handler.contains("for (const w of root.recapWindows)"));
    let at = qml.find("function keepRecapWindow(w)").unwrap();
    assert!(qml[at..at + 400].contains("w.closing.connect("));
    assert_eq!(qml.matches("root.keepRecapWindow(w)").count(), 2);
    assert_eq!(qml.matches("recapWindow().createObject(").count(), 2);
    let recap = include_str!("../qml/RecapWindow.qml");
    let at = recap.find("function reloadForMasking()").unwrap();
    let reload = &recap[at..];
    let reload = &reload[..reload.find("\n    }\n").unwrap()];
    // Its custom summary too (Codex).
    assert!(reload.contains("win.summarize(win.summaryKey, win.summaryOdb)"));
}

/// A body without tags is matched as it is drawn too: a no-break space, a
/// character reference, a character drawn as nothing or white space drawn
/// as one space inside a hidden name (Codex).
#[test]
fn a_hidden_name_in_a_body_without_tags_is_masked() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    set(mask(true, "attendee"));
    for written in [
        "Thanks Ann\u{a0}Lee",
        "Thanks Ann&nbsp;Lee",
        "Thanks An\u{ad}n Lee",
        "Thanks A&#110;n Lee",
        // White space drawn as one space (Codex security review), and a
        // lone "<" that is text, not a tag.
        "Thanks Ann  Lee",
        "Thanks Ann\tLee",
        "Thanks Ann\nLee",
        "Thanks Ann \r\n Lee",
        "Thanks Ann\u{2003}Lee",
        "Thanks Ann  Lee <3",
        "Thanks Ann&nbsp;Lee <3",
    ] {
        let mut v =
            json!([{ "sender_mri": PRESENTER, "sender_name": "Pat Presenter", "text": written }]);
        current().scrub(&mut v, false);
        let text = v[0]["text"].as_str().unwrap();
        assert!(text.starts_with("Thanks Attendee"), "{written:?}: {text:?}");
        assert!(!text.contains("Lee"), "{written:?}: {text:?}");
    }
    forget();
}

/// Four more from Codex: a bot's answers shown under its cards go when the
/// masking changes; an edit resolves its quote in the chat the edited
/// message shows in; a participant-list answer is published only into the
/// call it was asked for.
#[test]
fn edits_card_answers_and_late_recorder_answers_follow_their_own_view() {
    let qml = include_str!("../qml/BotCardActions.qml");
    let at = qml.find("function onMaskingGenerationChanged()").unwrap();
    assert!(qml[at..at + 300].contains("root.cardFooters = ({})"));
    let chat = include_str!("backend_chat.rs");
    assert_eq!(
        chat.matches("self.quote_from_view(&self.chat_of(&message_id.to_string()), quote_json)")
            .count(),
        2
    );
    let backend = include_str!("backend.rs");
    assert!(backend.contains("publish_compliance_then(&qt, found, Some(generation), move || {"));
    let at = backend.find("fn publish_compliance_then(").unwrap();
    assert!(backend[at..at + 900].contains("g != call_generation()"));
}

/// Forwarding checks a meeting chat's messages wherever they show, a
/// pop-out's included, so a permitted message still forwards (Codex).
#[test]
fn forwarding_reads_the_chat_where_it_shows() {
    let src = include_str!("backend_chat.rs");
    let at = src.find("pub(super) fn forward_ids(").unwrap();
    let body = &src[at..at + 1500];
    assert!(body.contains("let kept = self.chat_messages(&source);"));
}

/// The masking generation is bumped last, after every view (the windows'
/// too) is published again, so QML's handlers rebuild from masked views
/// (Codex).
#[test]
fn the_masking_generation_changes_after_every_view() {
    let src = include_str!("backend_chat.rs");
    let at = src.find("pub(crate) fn remask_chat_views()").unwrap();
    let body = &src[at..];
    let body = &body[..body.find("\n}\n").unwrap()];
    let bump = body.find("set_masking_generation(").unwrap();
    for later_than in [
        "refresh_thread_windows()",
        "refresh_typing()",
        "show_messages(",
        "publish_chats()",
    ] {
        assert!(
            body.find(later_than).unwrap() < bump,
            "{later_than} after the bump"
        );
    }
}

/// A recorder named in reduced form is asked about in an answered call too,
/// not only in a placed one (Codex).
#[test]
fn an_answered_call_asks_about_a_reduced_recorder_too() {
    let src = include_str!("backend.rs");
    let at = src.find("async fn fetch_compliance_of(").unwrap();
    let body = &src[at..at + 3000];
    assert!(body.contains("a.participants_reply_request(auth)"));
}

/// A bot's message sent for a hidden person (Polls, Workflows: "Ann Lee via
/// Polls") names them by their MRI, so the masking hides them; one with no
/// MRI is shown to an attendee only when the roster shows that name (Codex).
#[test]
fn the_person_a_bot_message_was_sent_for_is_masked() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    set(mask(true, "attendee"));
    let raw = json!([
        { "id": "1", "sender_mri": "28:polls", "sender": "Polls", "on_behalf_of": "Ann Lee", "on_behalf_of_mri": ANN },
        { "id": "2", "sender_mri": "28:polls", "sender": "Polls", "on_behalf_of": "Ann Lee", "on_behalf_of_mri": "" },
        { "id": "3", "sender_mri": "28:polls", "sender": "Polls", "on_behalf_of": "Pat Presenter", "on_behalf_of_mri": "" },
        { "id": "4", "sender_mri": "28:polls", "sender": "Polls", "on_behalf_of": "Zed Stranger" }
    ]);
    let shown: Value = serde_json::from_str(&scrub_chat_json(THREAD, &raw.to_string())).unwrap();
    assert_eq!(shown[0]["on_behalf_of"], "Attendee");
    assert_ne!(shown[0]["on_behalf_of_mri"], ANN);
    assert_eq!(shown[0]["sender"], "Polls");
    assert_eq!(shown[1]["on_behalf_of"], "Attendee");
    assert_eq!(shown[2]["on_behalf_of"], "Pat Presenter");
    assert_eq!(shown[3]["on_behalf_of"], "Attendee");
    // A presenter sees the names the roster gives them (no bare-name rule).
    set(mask(true, "presenter"));
    let shown: Value = serde_json::from_str(&scrub_chat_json(THREAD, &raw.to_string())).unwrap();
    assert_eq!(shown[3]["on_behalf_of"], "Zed Stranger");
    forget();
    // The message carries the MRI from the service's onbehalfof.
    let msg = include_str!("../../src/api/messages.rs");
    assert!(
        msg.contains("on_behalf_of_mri: on_behalf_of_mri(m.pointer(\"/properties/onbehalfof\")),")
    );
}

/// A name whose lower case is longer than its upper case ("İ" lower-cases
/// to two characters) is found across tags too: both sides fold the same
/// way (Codex).
#[test]
fn a_name_with_a_multi_character_lower_case_is_masked_across_tags() {
    let names = vec!["İpek Kaya".to_string()];
    let out = across_html(
        "<p>İ<b>pek</b> Kaya said hi</p>",
        &names,
        &[],
        "Attendee",
        true,
    );
    assert!(!out.contains("pek") && !out.contains("Kaya"), "{out}");
    assert!(out.contains("Attendee") && out.contains("said hi"), "{out}");
    // A name that ends inside a character's lower case isn't taken.
    let names = vec!["i".to_string()];
    assert_eq!(
        across_html("<p>İ</p>", &names, &[], "Attendee", true),
        "<p>İ</p>"
    );
}

/// Meeting Recaps' list masks each meeting by its own masking: its speakers
/// (named by object id) and its mentions (Codex).
#[test]
fn meeting_recaps_list_masks_each_meeting_by_its_own() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    set(mask(true, "attendee"));
    let ann_oid = ANN.trim_start_matches("8:orgid:");
    let pat_oid = PRESENTER.trim_start_matches("8:orgid:");
    let list = json!({ "days": [{ "day": "2026-12-16", "meetings": [
        { "threadId": THREAD, "subject": "Sync with Ann Lee",
          "speakers": [ { "displayName": "Ann Lee", "objectId": ann_oid, "tenantId": "t" },
                        { "displayName": "Pat Presenter", "objectId": pat_oid, "tenantId": "t" } ],
          "mentions": [ { "speaker": "Ann Lee", "speaker_mri": ANN, "text": "ask Pat" } ] },
        { "threadId": "19:meeting_other@thread.v2", "subject": "Other",
          "speakers": [ { "displayName": "Ann Lee", "objectId": ann_oid, "tenantId": "t" } ] }
    ] }], "next": 14 });
    let out: Value = serde_json::from_str(&recap_meetings(&list.to_string())).unwrap();
    let m = &out["days"][0]["meetings"][0];
    assert_eq!(m["speakers"][0]["displayName"], "Attendee");
    assert_eq!(m["speakers"][0]["objectId"], "");
    assert_eq!(m["speakers"][1]["displayName"], "Pat Presenter");
    assert_eq!(m["speakers"][1]["objectId"], pat_oid);
    assert_eq!(m["mentions"][0]["speaker"], "Attendee");
    assert!(!m["subject"].as_str().unwrap().contains("Ann Lee"));
    // Another meeting, with no masking of its own, as it is.
    assert_eq!(
        out["days"][0]["meetings"][1]["speakers"][0]["displayName"],
        "Ann Lee"
    );
    forget();
    let qobject = include_str!("backend_qobject.rs");
    assert!(qobject.contains("identity_mask::recap_meetings(&answer)"));
}

/// Meeting Recaps Home keeps its list after it's shown: a masking change
/// closes its popovers and reads the list again through the masking, an
/// answer asked for before it dropped (Codex).
#[test]
fn meeting_recaps_home_reloads_when_the_masking_changes() {
    let view = include_str!("../qml/MeetingRecapsView.qml");
    assert!(view.contains("function onMaskingGenerationChanged() { root.reloadForMasking() }"));
    let at = view.find("function reloadForMasking() {").unwrap();
    let f = &view[at..];
    let f = &f[..f.find("\n    }\n").unwrap()];
    for step in [
        "root.closeHomePopups()",
        "root.listGeneration++",
        "root.days = []",
        "root.loadMore()",
    ] {
        assert!(f.contains(step), "reloadForMasking() lacks {step}");
    }
    let at = view.find("function loadMore() {").unwrap();
    assert!(view[at..at + 600].contains("if (generation !== root.listGeneration) return"));
}

/// A hero or thumbnail card's sending button (messageBack, imBack, invoke,
/// postBack) goes back to its bot as the bot sent it, not masked (Codex).
#[test]
fn a_hero_card_button_goes_as_the_bot_sent_it() {
    use crate::backend::chat::{card_pairs, card_restored};
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    set(mask(true, "attendee"));
    let raw = json!([{ "id": "1", "sender_mri": "28:bot", "cards": [{ "content": {
        "title": "Assign",
        "buttons": [{ "type": "messageBack", "title": "Assign Ann Lee", "text": "assign",
            "displayText": "Assign Ann Lee", "value": { "assignee": "Ann Lee" } }] } }] }]);
    let masked: Value = serde_json::from_str(&scrub_chat_json(THREAD, &raw.to_string())).unwrap();
    let shown = masked[0]["cards"][0]["content"]["buttons"][0].clone();
    assert!(!shown.to_string().contains("Ann Lee"), "{shown}");
    let pairs = card_pairs(&raw[0], &masked[0]);
    let (action, _) = card_restored(&pairs, shown, json!({}));
    assert_eq!(action, raw[0]["cards"][0]["content"]["buttons"][0]);
    forget();
}

/// A preheat's events that come while its call is still being placed are
/// kept and noted on the call once it is: the recorder the preheat brings
/// in is answered and recording within about a second, and its full roster
/// entry came then and went unnoted (AC #6, measured live 2026-12-17:
/// OST's own join bringing the recorder in showed no notice in 4 of 5).
#[test]
fn a_preheat_keeps_the_recorders_entry_from_while_it_is_placed() {
    let src = include_str!("backend.rs");
    let at = src.find("async fn on_call_event(").unwrap();
    let event = &src[at..];
    let event = &event[..event.find("\n}\n").unwrap()];
    let pre = event
        .find("if let Some(p) = slot.preheat.as_mut().filter(|p| p.tag == tag) {")
        .unwrap();
    let branch = &event[pre..pre + 2600];
    assert!(branch.contains("Some(call) => call.note_compliance(&v),"));
    assert!(branch.contains("p.early.push(v);"));
    assert!(branch.contains("PREHEAT_EARLY_KEPT"));
    let at = src
        .find("let early = std::mem::take(&mut p.early);")
        .unwrap();
    let store = &src[at..at + 600];
    assert!(store.contains("call.note_compliance(v);"));
    assert!(store.contains("p.call = Some(call);"));
}

/// A recorder named in reduced form by an event that comes as the call is
/// joined, before the joined call is in the slot, is asked about once that
/// call is (AC #6, measured live 2026-12-16: the entry came 0.14 s after
/// the join's answer and went unasked), off the event path, by the event's
/// own call tag.
#[test]
fn a_reduced_recorder_seen_while_joining_is_asked_about_once_the_call_is_stored() {
    let src = include_str!("backend.rs");
    let at = src.find("async fn on_call_event(").unwrap();
    let event = &src[at..];
    let event = &event[..event.find("\n}\n").unwrap()];
    assert!(event.contains("let (qt, tag) = (qt.clone(), call_tag.clone());"));
    assert!(event.contains(
        "runtime().spawn(async move { fetch_compliance_of_call(&qt, reduced, tag).await });"
    ));
    assert!(!event.contains("fetch_compliance_of(qt, reduced).await"));
    let at = src.find("async fn fetch_compliance_of_call(").unwrap();
    let wait = &src[at..];
    let wait = &wait[..wait.find("\n}\n").unwrap()];
    assert!(wait.contains("(Some(c), _, Some(t)) => c.call_tag() == t,"));
    assert!(wait.contains("(None, Some(a), Some(t)) => a.call_tag() == Some(t),"));
    assert!(wait.contains("COMPLIANCE_CALL_WAIT"));
    // Asked again while the call is out of the slot for a request of its
    // own (measured live 2026-12-17: the lookup went silent), never dropped.
    assert!(wait.contains("stored && fetch_compliance_of(&qt, bots, 0).await"));
    assert!(wait.contains("until_asked(COMPLIANCE_CALL_WAIT, COMPLIANCE_CALL_POLL,"));
    let at = src.find("async fn fetch_compliance_of(").unwrap();
    let fetch = &src[at..];
    let fetch = &fetch[..fetch.find("\n}\n").unwrap()];
    assert!(fetch.contains(") -> bool {"));
    assert!(
        fetch.contains(
            "let Some(call) = compliance_call_key(&slot) else {\n            return false;"
        )
    );
    // Every lookup goes through the waiting one (seed_roster's, a held
    // call's and a held main meeting's included), but the bounded retry
    // after a failed one (retry_compliance_of, for the same call).
    assert_eq!(
        src.matches("fetch_compliance_of(").count(),
        3,
        "only its definition, fetch_compliance_of_call and retry_compliance_of"
    );
    let at = src.find("fn retry_compliance_of(").unwrap();
    assert!(src[at..at + 1400].contains("fetch_compliance_of(&qt, bots, attempt + 1).await;"));
}

/// The recorder lookup's call out of its slot for a moment (a request of its
/// own under way, as measured live 2026-12-17): the lookup tries again and
/// asks once the call is back, never dropping the recorder; a call that
/// never comes back ends it after the wait.
#[tokio::test(start_paused = true)]
async fn compliance_lookup_retries_while_its_call_is_out_of_the_slot() {
    use crate::backend::until_asked;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;
    // The slot: the call (its tag) is out of it for the first two looks,
    // then back.
    let slot: Arc<Mutex<Option<&str>>> = Arc::new(Mutex::new(None));
    let looks = Arc::new(Mutex::new(0));
    let asked: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let (s, l, a) = (slot.clone(), looks.clone(), asked.clone());
    let done = until_asked(
        Duration::from_secs(15),
        Duration::from_millis(250),
        move || {
            let (s, l, a) = (s.clone(), l.clone(), a.clone());
            async move {
                let mut n = l.lock().unwrap();
                *n += 1;
                if *n == 3 {
                    *s.lock().unwrap() = Some("tag-1");
                }
                // As fetch_compliance_of: no call in the slot, nothing asked.
                let Some(call) = *s.lock().unwrap() else {
                    return false;
                };
                a.lock().unwrap().push(format!("{call}:28:rec"));
                true
            }
        },
    )
    .await;
    assert!(done);
    assert_eq!(
        *looks.lock().unwrap(),
        3,
        "asked again until the call was back"
    );
    assert_eq!(
        *asked.lock().unwrap(),
        ["tag-1:28:rec"],
        "asked once, not dropped"
    );
    // A call that never comes back: the lookup ends after its wait.
    let start = tokio::time::Instant::now();
    let tries = Arc::new(Mutex::new(0));
    let t = tries.clone();
    let done = until_asked(
        Duration::from_secs(15),
        Duration::from_millis(250),
        move || {
            let t = t.clone();
            async move {
                *t.lock().unwrap() += 1;
                false
            }
        },
    )
    .await;
    assert!(!done);
    assert!(start.elapsed() >= Duration::from_secs(15));
    assert!(*tries.lock().unwrap() > 50);
}

/// A recorder that leaves is asked about anew when it comes back in reduced
/// form (its departure's state let go first), and an answer asked for
/// before a departure is dropped (Codex).
#[test]
fn a_recorder_back_after_leaving_is_asked_about_anew() {
    use crate::backend::{
        compliance_departures_of, compliance_returns, note_compliance_departures,
    };
    let bot = "28:orgid:7e57b07a-0000-4000-8000-00000000b0b1".to_string();
    let (call, held) = ("tag-shown-7e57", "tag-held-7e57");
    let one = std::slice::from_ref(&bot);
    assert_eq!(compliance_departures_of(call, &bot), 0);
    assert!(compliance_returns(call, one).is_empty());
    note_compliance_departures(call, one);
    assert_eq!(compliance_departures_of(call, &bot), 1);
    assert_eq!(compliance_returns(call, one), one);
    // Back once: not again until it leaves again.
    assert!(compliance_returns(call, one).is_empty());
    note_compliance_departures(call, one);
    assert_eq!(compliance_departures_of(call, &bot), 2);
    // The same recorder leaving a held call is that call's alone: the call
    // shown's count and its pending answers are untouched (Codex).
    note_compliance_departures(held, one);
    assert_eq!(compliance_departures_of(call, &bot), 2);
    assert_eq!(compliance_departures_of(held, &bot), 1);
    // Each call's return is its own.
    assert_eq!(compliance_returns(held, one), one);
    assert!(compliance_returns(held, one).is_empty());
    assert_eq!(compliance_returns(call, one), one);
    assert!(compliance_returns(call, one).is_empty());
    let src = include_str!("backend.rs");
    let at = src.find("async fn on_call_event(").unwrap();
    let event = &src[at..];
    let event = &event[..event.find("\n}\n").unwrap()];
    assert!(event.contains("note_compliance_departures(&compliance_key, &left);"));
    assert!(event.contains("let back = compliance_returns(&compliance_key, &reduced);"));
    assert!(event.contains("compliance::rejoined("));
    let at = src.find("async fn fetch_compliance_of(").unwrap();
    let fetch = &src[at..];
    let fetch = &fetch[..fetch.find("\n}\n").unwrap()];
    assert!(fetch.contains("let Some(call) = compliance_call_key(&slot) else {"));
    assert!(fetch.contains(".is_none_or(|(b, n)| compliance_departures_of(&call, b) == *n)"));
    let at = src.find("fn note_compliance_departures(").unwrap();
    let note = &src[at..];
    let note = &note[..note.find("\n}\n").unwrap()];
    assert!(note.contains("if asked.0 == call {"));
    // A held call's events (call waiting's hold, a main meeting held during
    // a breakout room) get the same, by their own call (Codex).
    let waiting = include_str!("call_waiting.rs");
    let at = waiting.find("pub(super) async fn held_event(").unwrap();
    let heldev = &waiting[at..];
    let heldev = &heldev[..heldev.find("\n}\n").unwrap()];
    assert!(heldev.contains("tag.unwrap_or_default(),"));
    assert!(heldev.contains("held_compliance_rejoins("));
    let at = src.find("c.note_reduced_bots(event);").unwrap();
    assert!(
        src[at..at + 2000].contains("held_compliance_rejoins(&tag, &recorders, &reduced, &held)")
    );
    let at = src.find("fn held_compliance_rejoins(").unwrap();
    let f = &src[at..];
    let f = &f[..f.find("\n}\n").unwrap()];
    assert!(f.contains("note_compliance_departures(call, &left);"));
    assert!(f.contains("compliance_returns(call, reduced)"));
    assert!(f.contains("compliance::rejoined("));
}

/// The hover card copies the hovered item's name and presence (shown until
/// its card loads, and again when a masked card has no name) and shows its
/// photo: a masking change closes it and lets them go (Codex).
#[test]
fn the_hover_card_lets_go_when_the_masking_changes() {
    let card = include_str!("../qml/HoverCard.qml");
    let at = card.find("function invalidate() {").unwrap();
    let f = &card[at..];
    let f = &f[..f.find("\n    }\n").unwrap()];
    for kept in [
        "root.fallbackName = \"\"",
        "root.fallbackPresence = \"\"",
        "root.pendingName = \"\"",
        "root.who = \"\"",
        "root.close()",
    ] {
        assert!(f.contains(kept), "invalidate() keeps {kept}");
    }
    let main = include_str!("../qml/Main.qml");
    let at = main
        .find("function onMaskingGenerationChanged() {")
        .unwrap();
    assert!(main[at..at + 200].contains("hoverCard.invalidate()"));
}

/// A recorder lookup still out when its call goes on hold: the held call
/// takes the recorder with it (its answer would be for a call no longer
/// shown and goes) and asks again on its way back; one whose state came
/// is no longer outstanding. Named before the joined call was stored, its
/// bookkeeping is filed under that call once it is (Codex).
#[test]
fn an_unresolved_recorder_goes_with_its_call_on_hold() {
    use crate::backend::{
        compliance_departures_of, compliance_resolved, note_compliance_departures,
        note_compliance_unresolved, rekey_compliance, take_unresolved,
    };
    let (call, other) = ("tag-unres-1", "tag-unres-2");
    let (a, b) = (
        "28:orgid:unres-a".to_string(),
        "28:orgid:unres-b".to_string(),
    );
    note_compliance_unresolved(call, &[a.clone(), b.clone()]);
    note_compliance_unresolved(other, std::slice::from_ref(&a));
    // b's state came; a's is still out.
    compliance_resolved(call, std::slice::from_ref(&b));
    assert_eq!(take_unresolved(call), std::slice::from_ref(&a));
    // Taken with the held call: not again, and the other call's untouched.
    assert!(take_unresolved(call).is_empty());
    assert_eq!(take_unresolved(other), std::slice::from_ref(&a));
    // Named under "" before the call was stored: filed under it now.
    note_compliance_unresolved("", std::slice::from_ref(&b));
    note_compliance_departures("", std::slice::from_ref(&b));
    rekey_compliance("", call, std::slice::from_ref(&b));
    assert_eq!(compliance_departures_of(call, &b), 1);
    assert_eq!(compliance_departures_of("", &b), 0);
    assert_eq!(take_unresolved(call), std::slice::from_ref(&b));
    assert!(!take_unresolved("").contains(&b));
    // Wired: the hold takes them, the answer resolves them only once
    // published into its call, and the event's key is the call shown's.
    let waiting = include_str!("call_waiting.rs");
    let at = waiting.find("fn hold_shown(").unwrap();
    assert!(waiting[at..at + 900].contains("for b in unresolved_of_shown(slot) {"));
    let src = include_str!("backend.rs");
    let at = src.find("async fn fetch_compliance_of(").unwrap();
    let fetch = &src[at..];
    let fetch = &fetch[..fetch.find("\n}\n").unwrap()];
    assert!(fetch.contains("route_compliance_answer(&qt, found, generation, &call).await;"));
    assert!(fetch.contains("rekey_compliance(\"\", &call, &bots);"));
    // The answer goes to its own call wherever it is (Codex): the call
    // shown (generation checked too), the held main meeting (a breakout
    // join changes no generation), a call-waiting held call, or nowhere.
    let at = src.find("async fn route_compliance_answer(").unwrap();
    let route = &src[at..];
    let route = &route[..route.find("\n}\n").unwrap()];
    assert!(route.contains("if compliance_call_key(&slot).as_deref() == Some(call.as_str()) {"));
    assert!(route.contains("publish_compliance_then(&qt, found, Some(generation), move || {"));
    assert!(route.contains("compliance_resolved(&call, &said)"));
    assert!(route.contains(".is_some_and(|(c, _, _)| c.call_tag() == call)"));
    assert!(route.contains("calling::held_main_compliance()"));
    assert!(route.contains("call_waiting::compliance_answer_for_held(&mut slot, &call, &found)"));
    assert!(route.contains("slot.outgoing.is_some() || slot.active.is_some()"));
    let at = src.find("fn publish_compliance_then(").unwrap();
    let publish = &src[at..];
    let publish = &publish[..publish.find("\n}\n").unwrap()];
    assert!(publish.contains("published();"));
    let at = src.find("async fn on_call_event(").unwrap();
    let event = &src[at..];
    let event = &event[..event.find("\n}\n").unwrap()];
    assert!(event.contains("note_compliance_unresolved(&compliance_key, &reduced);"));
    assert!(event.contains("compliance_resolved(&compliance_key, &said);"));
}

/// A recorder named only in reduced form while its call is held (call
/// waiting's hold, or a main meeting held during a breakout room) is asked
/// about when the call comes back, from the Qt thread after its generation
/// changes (Codex).
#[test]
fn a_held_call_asks_about_its_reduced_recorders_when_back() {
    let waiting = include_str!("call_waiting.rs");
    let at = waiting.find("pub(super) async fn held_event(").unwrap();
    let held = &waiting[at..];
    let held = &held[..held.find("\n}\n").unwrap()];
    assert!(held.contains("compliance::reduced_bots(&v)"));
    assert!(held.contains("held.ui.reduced_bots.push(b)"));
    let at = waiting
        .find("let reduced = std::mem::take(&mut ui.reduced_bots);")
        .unwrap();
    let back = &waiting[at..at + 500];
    let restore = back.find("this.restore_held_call(ui)").unwrap();
    assert!(back[restore..].contains("fetch_compliance_of_call(&qt, reduced, None)"));
    let backend = include_str!("backend.rs");
    assert!(backend.contains("c.note_reduced_bots(event);"));
    let calling = include_str!("backend_calling.rs");
    let at = calling.find("let reduced = main.reduced_bots();").unwrap();
    let back = &calling[at..];
    let back = &back[..back.find("\n    }\n").unwrap()];
    let shown = back.find("show_joined(view, false)").unwrap();
    assert!(back[shown..].contains("fetch_compliance_of_call(&qt, reduced, None)"));
}

/// A recap's mentions name their speakers by MRI (from the object id the
/// service gives), so the masking hides a hidden speaker's name and photo
/// id even when the roster never carried their real name (Codex).
#[test]
fn recap_mention_speakers_are_masked_by_identity() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    set(mask(true, "attendee"));
    let reply = json!({ "mentions": { "count": 1, "items": [
        { "speaker": "Annie Leigh", "speaker_mri": ANN, "text": "ask Pat" } ] },
        "recapMentions": [{ "mentionedByUserId": ANN, "mentionedByUserDisplayName": "Annie Leigh" }] });
    let shown: Value = serde_json::from_str(&scrub_chat_json(THREAD, &reply.to_string())).unwrap();
    let item = &shown["mentions"]["items"][0];
    assert_eq!(item["speaker"], "Attendee");
    assert_ne!(item["speaker_mri"], ANN);
    let m = &shown["recapMentions"][0];
    assert_eq!(m["mentionedByUserDisplayName"], "Attendee");
    assert_ne!(m["mentionedByUserId"], ANN);
    forget();
}

/// A name split by a line break or a block's edge (drawn as a break) is
/// found and masked too (Codex security review).
#[test]
fn a_hidden_name_split_by_a_break_is_masked() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    set(mask(true, "attendee"));
    for written in [
        "<p>Thanks Ann<br>Lee</p>",
        "<p>Thanks Ann<br/>Lee</p>",
        "<div>Ann</div><div>Lee</div>",
    ] {
        let mut v =
            json!([{ "sender_mri": PRESENTER, "sender_name": "Pat Presenter", "html": written }]);
        current().scrub(&mut v, false);
        let html = v[0]["html"].as_str().unwrap();
        let shown: String = html
            .split('<')
            .map(|p| p.split_once('>').map_or(p, |(_, t)| t))
            .collect();
        assert!(
            !shown.contains("Lee") && shown.contains("Attendee"),
            "{written}: {html}"
        );
    }
    forget();
}

/// Demoted, the real names given you go for people who have left too: the
/// one who left while you presented is hidden like anyone masked, and the
/// name is taken out of the text (Codex). Not demoted, they stay as given.
#[test]
fn a_demotion_hides_the_people_who_left_too() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    let without_bob = |role: &str| -> Vec<Value> {
        roster(role)
            .into_iter()
            .filter(|p| p["id"] != BOB)
            .collect()
    };
    let make = |people: &[Value]| mask_of(true, people, ME, THREAD, "Attendee", "Attendee (%1)");
    // Presenting, Bob's real name given; he leaves; still presenting.
    set(make(&roster("presenter")));
    assert_eq!(
        current().revealed.get(&canon(BOB)).map(String::as_str),
        Some("Bob Ray")
    );
    set(make(&without_bob("presenter")));
    assert_eq!(current().hide(BOB).map(|m| m.identity_shown), Some(true));
    // Then made an attendee.
    set(make(&without_bob("attendee")));
    let m = current();
    assert_eq!(m.hide(BOB), Some(hidden()));
    assert!(m.identity_hidden(BOB));
    assert!(m.hidden_names.contains(&"Bob Ray".to_string()));
    let text = scrub_chat_json(
        THREAD,
        &json!([{ "id": "1", "text": "ask Bob Ray" }]).to_string(),
    );
    assert!(!text.contains("Bob Ray"), "{text}");
    forget();
    // Still in the meeting when demoted, the roster now naming him only
    // "Attendee" (his real name dropped): the name given before is still
    // taken out of the text (Codex).
    set(make(&roster("presenter")));
    let demoted: Vec<Value> = roster("attendee")
        .into_iter()
        .map(|p| {
            if p["id"] == BOB {
                json!({ "id": BOB, "name": "Attendee", "role": "attendee", "identity_masked": true })
            } else {
                p
            }
        })
        .collect();
    set(make(&demoted));
    let m = current();
    assert!(m.identity_hidden(BOB));
    assert!(
        m.hidden_names.contains(&"Bob Ray".to_string()),
        "{:?}",
        m.hidden_names
    );
    let text = scrub_chat_json(
        THREAD,
        &json!([{ "id": "1", "text": "ask Bob Ray" }]).to_string(),
    );
    assert!(!text.contains("Bob Ray"), "{text}");
    forget();
}

/// A held call's roster drops the real names when the viewer is demoted
/// while it is held, as the live roster does (Codex).
#[test]
fn a_held_call_drops_the_real_names_on_demotion() {
    let src = include_str!("call_waiting.rs");
    let at = src
        .find("teams_cli::calling::roster::apply(&mut held.ui.roster, delta);")
        .unwrap();
    assert!(
        src[at..at + 600]
            .contains("drop_unmasked_if_demoted(&before, &mut held.ui.roster, &viewer)")
    );
    let live = include_str!("backend_calling.rs");
    assert!(live.contains("drop_unmasked_if_demoted(&before, &mut roster, &viewer)"));
}

/// A recap's transcript speakers are masked again as the answer is
/// published (the masking can begin while it loads), and a rule or any
/// block edge reads as a break (Codex).
#[test]
fn recap_speakers_at_publication_and_every_break() {
    let src = include_str!("backend_qobject.rs");
    assert!(src.contains("Some(thread) if kind.starts_with(\"recap\") => identity_mask::recap_bare_names(thread, &answer)"));
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    set(mask(true, "attendee"));
    for written in [
        "<p>Ann<hr>Lee</p>",
        "<pre>Ann</pre><pre>Lee</pre>",
        "<table><tr><td>Ann</td><td>Lee</td></tr></table>",
    ] {
        let mut v =
            json!([{ "sender_mri": PRESENTER, "sender_name": "Pat Presenter", "html": written }]);
        current().scrub(&mut v, false);
        let html = v[0]["html"].as_str().unwrap();
        let shown: String = html
            .split('<')
            .map(|p| p.split_once('>').map_or(p, |(_, t)| t))
            .collect();
        assert!(
            !shown.contains("Lee") && shown.contains("Attendee"),
            "{written}: {html}"
        );
    }
    forget();
}

/// Compose's Everyone counts the chat's members, the ones a meeting hides
/// from you included (an identity-free count), not the masked member list
/// (Codex).
#[test]
fn everyone_counts_every_member() {
    let m = mask(true, "attendee");
    let json = format!(
        r#"[{{"mri":"{ANN}","name":"Ann Lee"}},{{"mri":"{BOB}","name":"Bob Ray"}},{{"mri":"{ME}","name":"Me Self"}},{{"mri":"{PRESENTER}","name":"Pat Presenter"}}]"#
    );
    let out = members_json(Some(&m), &json);
    assert!(!out.contains("Ann Lee") && !out.contains(ANN), "{out}");
    let v: Value = serde_json::from_str(&out).unwrap();
    let shown = v.as_array().unwrap();
    assert_eq!(shown.len(), 3);
    assert!(shown.iter().all(|p| p["chat_size"] == 4), "{out}");
    let open = members_json(None, &json);
    let v: Value = serde_json::from_str(&open).unwrap();
    assert!(v.as_array().unwrap().iter().all(|p| p["chat_size"] == 4));
    assert_eq!(members_json(None, "not json"), "not json");
    let chat = include_str!("backend_chat.rs");
    let at = chat.find("pub(super) fn show_chat_members(").unwrap();
    assert!(chat[at..at + 500].contains("identity_mask::members_json("));
    let qml = include_str!("../qml/Conversation.qml");
    assert!(qml.contains("roster[0].chat_size"));
}

/// A hidden name written in another canonical form than the roster's ("é"
/// as one character or as "e" and a combining accent), in any case, plain
/// or across tags, is masked: names and text are compared in one form
/// (fold; Codex security review).
#[test]
fn a_hidden_name_in_another_canonical_form_is_masked() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    let nfc = "Jos\u{e9} \u{c1}lvarez";
    let nfd = "Jose\u{301} A\u{301}lvarez";
    for (roster_name, written) in [(nfc, nfd), (nfd, nfc)] {
        forget();
        let mut r = roster("attendee");
        r[1]["name"] = json!(roster_name);
        set(mask_of(true, &r, ME, THREAD, "Attendee", "Attendee (%1)"));
        for body in [
            format!("Thanks {written}"),
            format!("Thanks {}", written.to_uppercase()),
            format!("<p>Thanks {written}!</p>"),
            format!("<p>Thanks <b>{written}</b>!</p>"),
        ] {
            let mut v =
                json!([{ "sender_mri": PRESENTER, "sender_name": "Pat Presenter", "text": body }]);
            current().scrub(&mut v, false);
            let text = v[0]["text"].as_str().unwrap();
            assert!(text.contains("Attendee"), "{body:?}: {text:?}");
            assert!(!fold(text).contains("lvarez"), "{body:?}: {text:?}");
        }
    }
    // Names compared with names the same way: the roster showing the name
    // in the other form leaves it shown (bare_name).
    forget();
    let mut r = roster("attendee");
    r[3]["name"] = json!(nfc);
    let m = mask_of(true, &r, ME, THREAD, "Attendee", "Attendee (%1)");
    let mut e = json!({ "speaker": nfd });
    m.bare_name(&mut e, "speaker");
    assert_eq!(e["speaker"], nfd);
    forget();
}

/// Marks that a canonical form reorders (a dot below written after an
/// acute) are matched in that form, a mark drawn after a hidden name
/// doesn't keep it, a Greek final sigma is a sigma, and a name ending
/// inside a character's decomposition isn't taken (Codex security review).
#[test]
fn canonical_forms_marks_and_final_sigma_are_matched_as_drawn() {
    let names = vec!["Ta\u{323}\u{301}m Vo".to_string()];
    let out = across_html(
        "<p>Hi Ta\u{301}\u{323}m Vo!</p>",
        &names,
        &[],
        "Attendee",
        true,
    );
    assert_eq!(out, "<p>Hi Attendee!</p>");
    let out = across_html(
        "<p>Hi T<b>a\u{301}</b>\u{323}m Vo!</p>",
        &names,
        &[],
        "Attendee",
        true,
    );
    assert!(out.contains("Attendee") && !out.contains("Vo"), "{out}");
    let names = vec!["Ann Lee".to_string()];
    for html in [
        "<p>Hi Ann Lee\u{332}</p>",
        "<p>Hi <b>Ann</b> Lee\u{332}</p>",
    ] {
        let out = across_html(html, &names, &[], "Attendee", true);
        assert!(!out.contains("Lee"), "{html:?}: {out}");
    }
    let names = vec!["Ν\u{3af}κος Παππ\u{3ac}ς".to_string()];
    let out = across_html("ΝΊΚΟΣ ΠΑΠΠΆΣ said", &names, &[], "Attendee", false);
    assert_eq!(out, "Attendee said");
    let names = vec!["Jose".to_string()];
    assert_eq!(
        across_html("<p>Jos\u{e9}</p>", &names, &[], "Attendee", true),
        "<p>Jos\u{e9}</p>"
    );
}

/// Calls history rows of a meeting that hides its attendees show them as
/// it does: no hidden person's id, name, given name or photo (Codex
/// security review); another chat's rows are as they were.
#[test]
fn calls_history_rows_are_masked_by_their_meeting() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    set(mask(true, "attendee"));
    let calls = json!([
        { "message_id": "1", "thread_id": THREAD, "is_group": true, "title": "",
          "peer_mri": ANN, "peer_name": "Ann Lee",
          "originator_mri": ANN, "originator_name": "Ann Lee",
          "participants": [ { "mri": ANN, "name": "Ann Lee", "given": "Ann" },
                            { "mri": PRESENTER, "name": "Pat Presenter", "given": "Pat" } ] },
        { "message_id": "2", "thread_id": "19:other@thread.v2", "is_group": false,
          "peer_mri": ANN, "peer_name": "Ann Lee", "participants": [] }
    ])
    .to_string();
    let out: Value = serde_json::from_str(&scrub_rows_by_chat(&calls, "thread_id")).unwrap();
    let row = out[0].to_string();
    assert!(!row.contains("Ann") && !row.contains(ANN), "{row}");
    assert_eq!(out[0]["participants"][1]["given"], "Pat");
    assert_eq!(out[1]["peer_name"], "Ann Lee");
    // Published masked, from the raw copy, again when the masking changes.
    let calling = include_str!("backend_calling.rs");
    assert!(calling.contains("scrub_rows_by_chat(raw, \"thread_id\")"));
    assert!(!calling.contains("calls_json.to_string()"));
    forget();
}

/// A recap's task owners are named with no identity, as its transcript's
/// speakers are: one the masking hides is the attendee label, in the AI
/// notes' tasks and in Meeting Recaps' action items alike; a presenter the
/// roster shows keeps their name (Codex).
#[test]
fn recap_task_owners_with_no_identity_are_masked() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    set(mask(true, "attendee"));
    let notes = json!({ "notes": [], "tasks": [
        { "title": "Budget", "text": "Check the numbers.", "owner": "Ann Lee" },
        { "title": "Room", "text": "Book the room.", "owner": "Pat Presenter" } ] });
    let out: Value = serde_json::from_str(&recap_bare_names(THREAD, &notes.to_string())).unwrap();
    assert_eq!(out["tasks"][0]["owner"], "Attendee");
    assert_eq!(out["tasks"][1]["owner"], "Pat Presenter");
    let list = json!({ "days": [{ "day": "2026-12-17", "meetings": [
        { "threadId": THREAD, "subject": "Sync", "speakers": [],
          "actionItems": [ { "actionItemTitle": "Budget", "displayCleanContent": "Check.", "ownerName": "Ann Lee" },
                           { "actionItemTitle": "Room", "displayCleanContent": "Book.", "ownerName": "Pat Presenter" } ] } ] }] });
    let out: Value = serde_json::from_str(&recap_meetings(&list.to_string())).unwrap();
    let items = &out["days"][0]["meetings"][0]["actionItems"];
    assert_eq!(items[0]["ownerName"], "Attendee");
    assert_eq!(items[1]["ownerName"], "Pat Presenter");
    // Every recap answer about a meeting gets the pass, not only recapOpen.
    let qobject = include_str!("backend_qobject.rs");
    assert!(qobject.contains("Some(thread) if kind.starts_with(\"recap\") => identity_mask::recap_bare_names(thread, &answer)"));
    forget();
}

/// How a key that looks like it holds a person's name is shown in a
/// meeting that hides attendees' names (the name fields' audit, Codex: it
/// found a leak one surface per round).
#[derive(Debug)]
enum Name {
    /// A name beside an identity (this key, in the same object): masked
    /// with it (`name_keys`, or emptied as a DETAIL_KEYS detail).
    Paired(&'static str),
    /// It holds people's identities (an MRI, or objects with one): a token
    /// when hidden, and the names beside them paired.
    Identity(&'static str),
    /// A name with no identity: the bare-name rule (shown only when the
    /// roster shows that name as it is).
    Bare(&'static str),
    /// Shown as it is by design, as Teams shows it.
    Shown(&'static str),
    /// Not a meeting's people (why).
    NotPeople(&'static str),
}
use Name::*;

/// Words that look like they name someone (besides keys ending in "name"
/// or "names").
const NAME_WORDS: [&str; 36] = [
    "owner",
    "speaker",
    "from",
    "author",
    "organizer",
    "createdby",
    "created_by",
    "lastmodifiedby",
    "last_modified_by",
    "given",
    "surname",
    "sender",
    "user",
    "who",
    "typing",
    "reader",
    "readers",
    "by",
    "first",
    "last",
    "initials",
    "alias",
    "caller",
    "callee",
    "peer",
    "attendee",
    "participant",
    "mentioned",
    "assignee",
    "actor",
    "creator",
    "inviter",
    "initiator",
    "presenter",
    "transferor",
    "originator",
];

fn name_like(k: &str) -> bool {
    let l = k.to_ascii_lowercase();
    l.ends_with("name") || l.ends_with("names") || NAME_WORDS.contains(&l.as_str())
}

/// The name-like keys `src` (a source file, its tests cut off) puts in the
/// JSON it builds: a JSON key (`"k": …`), an index set (`["k"] = …`), an
/// insert (`.insert("k".…`), and a serialized struct's fields.
fn name_like_keys(src: &str) -> Vec<String> {
    let b = src.as_bytes();
    let ident = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(off) = src[i..].find('"') {
        let q = i + off;
        let mut j = q + 1;
        while j < b.len() && ident(b[j]) {
            j += 1;
        }
        if j == q + 1 || j >= b.len() || b[j] != b'"' {
            i = q + 1;
            continue;
        }
        let k = &src[q + 1..j];
        let mut t = j + 1;
        while t < b.len() && matches!(b[t], b' ' | b'\t' | b'\r' | b'\n') {
            t += 1;
        }
        let colon = b.get(t) == Some(&b':') && b.get(t + 1) != Some(&b':');
        let index = !colon && b.get(t) == Some(&b']') && q > 0 && b[q - 1] == b'[' && {
            let mut u = t + 1;
            while u < b.len() && matches!(b[u], b' ' | b'\t') {
                u += 1;
            }
            b.get(u) == Some(&b'=') && b.get(u + 1) != Some(&b'=')
        };
        let insert = !colon
            && !index
            && q >= 8
            && &b[q - 8..q] == b".insert("
            && b.get(j + 1) == Some(&b'.');
        if (colon || index || insert) && name_like(k) {
            out.push(k.to_string());
        }
        i = j + 1;
    }
    // Serialized structs' fields.
    let mut p = 0;
    while let Some(d) = src[p..].find("#[derive(").map(|d| p + d) {
        let Some(e) = src[d..].find(")]").map(|e| d + e) else {
            break;
        };
        p = e + 2;
        if !src[d..e].contains("Serialize") {
            continue;
        }
        let Some(st) = src[p..].find("struct ").map(|s| p + s) else {
            continue;
        };
        let Some(br) = src[st..].find('{').map(|x| st + x) else {
            continue;
        };
        if src[p..br].contains(';') {
            continue;
        }
        let mut depth = 1;
        let mut q = br + 1;
        while q < b.len() && depth > 0 {
            match b[q] {
                b'{' => depth += 1,
                b'}' => depth -= 1,
                _ => {}
            }
            q += 1;
        }
        for line in src[br + 1..q.saturating_sub(1)].split('\n') {
            let l = line.trim();
            let Some(rest) = l
                .strip_prefix("pub(crate) ")
                .or_else(|| l.strip_prefix("pub "))
            else {
                continue;
            };
            let name = rest.split(':').next().unwrap_or_default().trim();
            if !name.is_empty() && name.bytes().all(ident) && name_like(name) {
                out.push(name.to_string());
            }
        }
    }
    out
}

/// Every key that looks like it holds a person's name, in the JSON the app
/// builds from what it reads (src/, src/api, src/calling, desktop/src),
/// is classified once (NAME_FIELDS): masked beside an identity, an
/// identity itself, the bare-name rule, shown by design, or not a
/// meeting's people. A new one fails here until it is classified (Codex
/// found the unclassified ones one surface per round).
#[test]
fn every_name_like_field_is_classified() {
    let desktop = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = desktop.parent().unwrap();
    let mut found = std::collections::BTreeSet::new();
    for dir in [
        root.join("src"),
        root.join("src/api"),
        root.join("src/calling"),
        desktop.join("src"),
    ] {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let file = path.file_name().unwrap().to_string_lossy().to_string();
            if !file.ends_with(".rs") || file.ends_with("_tests.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let text = text
                .find("\n#[cfg(test)]\nmod ")
                .map_or(text.as_str(), |c| &text[..c]);
            found.extend(name_like_keys(text));
        }
    }
    let listed: std::collections::BTreeSet<String> =
        NAME_FIELDS.iter().map(|(k, _)| k.to_string()).collect();
    let new: Vec<_> = found.difference(&listed).collect();
    assert!(
        new.is_empty(),
        "name-like fields not classified in NAME_FIELDS: {new:?}"
    );
    let gone: Vec<_> = listed.difference(&found).collect();
    assert!(
        gone.is_empty(),
        "NAME_FIELDS lists fields no longer built: {gone:?}"
    );
    // Each class holds: a paired name is one its identity's masking
    // overwrites (or empties); a bare one is under the bare-name rule.
    let mask = include_str!("backend_identity_mask.rs");
    for (k, class) in NAME_FIELDS {
        match class {
            Paired(id) => assert!(
                name_keys(id, true)
                    .iter()
                    .chain(&name_keys(id, false))
                    .any(|n| n == k)
                    || DETAIL_KEYS.contains(&k),
                "{k}: not masked beside {id}"
            ),
            Bare(why) => assert!(
                !why.is_empty() && mask.contains(&format!("\"{k}\"")),
                "{k}: no bare-name rule names it"
            ),
            Identity(why) | Shown(why) | NotPeople(why) => assert!(!why.is_empty()),
        }
    }
}

/// Every name-like field the app builds, and how a meeting that hides
/// attendees' names shows it (every_name_like_field_is_classified).
const NAME_FIELDS: [(&str, Name); 159] = [
    ("__typename", NotPeople("a GraphQL type tag")),
    (
        "actor",
        Identity(
            "a chat event's or an activity's actor (an MRI): a token when hidden; a file activity's actor is SharePoint data",
        ),
    ),
    ("actor_name", Paired("actor_mri")),
    (
        "agentName",
        NotPeople("an app, agent, bot or service's name"),
    ),
    (
        "alias",
        NotPeople("your contacts' and a channel's aliases: not a meeting's"),
    ),
    (
        "app_name",
        NotPeople("an app, agent, bot or service's name"),
    ),
    ("appName", NotPeople("an app, agent, bot or service's name")),
    (
        "AppName",
        NotPeople(
            "a service field the app reads or asks for; what it holds goes out under the app's own keys",
        ),
    ),
    (
        "assignee",
        Identity("the harness's stand-in card's person (an MRI)"),
    ),
    (
        "attendantName",
        NotPeople("a call's attendant type (\"PersonalAttendant\")"),
    ),
    (
        "attendee",
        NotPeople("the masking's attendee label, and a share gate's role"),
    ),
    (
        "author",
        NotPeople("app reviews, Discover posts and file comments; a Copilot request's role"),
    ),
    (
        "Author",
        NotPeople(
            "a service field the app reads or asks for; what it holds goes out under the app's own keys",
        ),
    ),
    (
        "author_name",
        NotPeople("a Discover post's author: not a meeting's"),
    ),
    (
        "by",
        NotPeople(
            "files, versions and file search: SharePoint data, not a meeting's view; an event card's",
        ),
    ),
    ("by_name", Paired("by_mri")),
    (
        "by_names",
        Shown("an event's presenters: shown as Teams shows them"),
    ),
    (
        "CalendarName",
        NotPeople("a team, channel, chat, calendar, tag or folder's name"),
    ),
    ("categoryName", NotPeople("a category")),
    (
        "channel_name",
        NotPeople("a team, channel, chat, calendar, tag or folder's name"),
    ),
    (
        "channelDisplayName",
        NotPeople("a team, channel, chat, calendar, tag or folder's name"),
    ),
    (
        "channelName",
        NotPeople("a team, channel, chat, calendar, tag or folder's name"),
    ),
    (
        "ChannelName",
        NotPeople(
            "a service field the app reads or asks for; what it holds goes out under the app's own keys",
        ),
    ),
    ("channelOrganizationName", NotPeople("an organization")),
    (
        "chatName",
        NotPeople("a chat's name (its topic: text, scrubbed)"),
    ),
    (
        "clientAppName",
        NotPeople("an app, agent, bot or service's name"),
    ),
    ("commandName", NotPeople("a room remote's command")),
    (
        "created_by",
        NotPeople("files, versions and file search: SharePoint data, not a meeting's view"),
    ),
    (
        "createdBy",
        NotPeople("files, versions and file search: SharePoint data, not a meeting's view"),
    ),
    (
        "CreatedBy",
        NotPeople("files, versions and file search: SharePoint data, not a meeting's view"),
    ),
    (
        "creator",
        Identity("a chat note's, custom emoji's or tab's creator (an MRI): a token when hidden"),
    ),
    ("creator_name", Paired("creator")),
    ("CustomizedItemName", NotPeople("a copied item")),
    ("developerName", NotPeople("an app's developer")),
    ("device_name", NotPeople("a device")),
    ("deviceName", NotPeople("a device")),
    (
        "DimensionName",
        NotPeople(
            "a service field the app reads or asks for; what it holds goes out under the app's own keys",
        ),
    ),
    ("display_name", Paired("mri")),
    ("displayName", Paired("id")),
    (
        "DisplayName",
        NotPeople(
            "a service field the app reads or asks for; what it holds goes out under the app's own keys",
        ),
    ),
    ("eventTemplateName", NotPeople("an email template")),
    ("fieldName", NotPeople("a form field")),
    ("FieldName", NotPeople("a form field")),
    ("file_name", NotPeople("a file")),
    ("fileName", NotPeople("a file")),
    ("FileName", NotPeople("a file")),
    ("filename", NotPeople("a file")),
    ("first", NotPeople("your contacts: not a meeting's")),
    (
        "firstChannelName",
        NotPeople("a team, channel, chat, calendar, tag or folder's name"),
    ),
    (
        "firstName",
        NotPeople("an event's registration form and your own profile"),
    ),
    (
        "folderName",
        NotPeople("a team, channel, chat, calendar, tag or folder's name"),
    ),
    ("foreign_language_name", NotPeople("a language")),
    (
        "friendlyname",
        NotPeople("read into ChatEvent.names, which isn't serialized"),
    ),
    (
        "from",
        NotPeople(
            "a request's or raw message's sender address; the views carry sender / sender_mri",
        ),
    ),
    (
        "From",
        NotPeople(
            "a service field the app reads or asks for; what it holds goes out under the app's own keys",
        ),
    ),
    (
        "from_name",
        NotPeople("a voicemail's caller: a call, not a meeting"),
    ),
    ("given", Paired("mri")),
    ("givenName", Paired("mri")),
    (
        "groupCallInitiatorDisplayName",
        NotPeople("an incoming group call's caller (its toast; not a meeting view)"),
    ),
    (
        "GroupName",
        NotPeople("a team, channel, chat, calendar, tag or folder's name"),
    ),
    ("headerName", NotPeople("a 1:1 call toast's header")),
    (
        "hidden_names",
        NotPeople("the masking's own kept state, not a view"),
    ),
    ("hostName", NotPeople("an app host")),
    (
        "imdisplayname",
        NotPeople("the service's raw sender name, read into sender beside sender_mri"),
    ),
    (
        "initiator",
        Identity("a live call's or call log's initiator (an MRI): a token when hidden"),
    ),
    ("initiator_name", Paired("initiator")),
    ("initiatorName", Paired("initiator")),
    (
        "inviter",
        Identity("a chat request's inviter (an MRI): a token when hidden"),
    ),
    ("inviterName", Paired("inviter")),
    ("last", NotPeople("your contacts: not a meeting's")),
    (
        "lastModifiedBy",
        NotPeople("files, versions and file search: SharePoint data, not a meeting's view"),
    ),
    (
        "lastName",
        NotPeople("an event's registration form and your own profile"),
    ),
    (
        "LastSharedWithMailboxOwnerByDisplayName",
        NotPeople(
            "a service field the app reads or asks for; what it holds goes out under the app's own keys",
        ),
    ),
    ("loginName", NotPeople("a sharing link's login")),
    ("manufacturerName", NotPeople("a device")),
    (
        "memberNames",
        Bare("a chat row's members' names (go-to search): only those the roster shows (row_names)"),
    ),
    (
        "mentioned",
        Identity("a card mention's person ({id, name}): its name paired by its id"),
    ),
    ("mentionedByUserDisplayName", Paired("mentionedByUserId")),
    (
        "ModifiedByDisplayName",
        NotPeople(
            "a service field the app reads or asks for; what it holds goes out under the app's own keys",
        ),
    ),
    ("name", Paired("id")),
    (
        "Name",
        NotPeople(
            "a service field the app reads or asks for; what it holds goes out under the app's own keys",
        ),
    ),
    (
        "names",
        NotPeople("ChatEvent.names (not serialized), contacts and request fields"),
    ),
    ("native_name", NotPeople("a language")),
    (
        "newGroupName",
        NotPeople("a team, channel, chat, calendar, tag or folder's name"),
    ),
    ("nickname", NotPeople("your contacts: not a meeting's")),
    (
        "nonMaskedDisplayName",
        NotPeople("the roster's raw field, read into unmasked_name"),
    ),
    ("oldName", NotPeople("a file's")),
    ("operationName", NotPeople("a GraphQL operation")),
    (
        "organizer",
        Shown("a meeting's organizer: shown as is (Teams hides attendees, not organizers)"),
    ),
    (
        "Organizer",
        Shown("a meeting's organizer: shown as is (Teams hides attendees, not organizers)"),
    ),
    (
        "organizer_name",
        Shown("a meeting's organizer: shown as is (Teams hides attendees, not organizers)"),
    ),
    (
        "OrganizerName",
        Shown("a meeting's organizer: shown as is (Teams hides attendees, not organizers)"),
    ),
    (
        "organizerName",
        Shown("a meeting's organizer: shown as is (Teams hides attendees, not organizers)"),
    ),
    (
        "originator",
        Identity("a call log's originator (an MRI): a token when hidden"),
    ),
    ("originator_name", Paired("originator_mri")),
    (
        "owner",
        Bare(
            "a recap's task owner (RECAP_BARE_NAMES); a team's, channel's or file's owner elsewhere",
        ),
    ),
    (
        "OwnerDisplayName",
        NotPeople(
            "a service field the app reads or asks for; what it holds goes out under the app's own keys",
        ),
    ),
    (
        "ownerName",
        Bare("a Meeting Recaps action item's owner (RECAP_BARE_NAMES)"),
    ),
    ("parent_name", NotPeople("a folder")),
    (
        "participant",
        Identity("a call's participant object ({id})"),
    ),
    ("peer_name", Paired("peer_mri")),
    (
        "plain_name",
        NotPeople("a people search's name without highlights: the directory, not a meeting"),
    ),
    ("platformName", NotPeople("a platform")),
    ("Playlist_listName", NotPeople("a playlist")),
    ("preferred_username", NotPeople("your own sign-in")),
    (
        "presenter",
        Identity("a share's presenter (an MRI): a token when hidden"),
    ),
    ("presenter_name", Paired("presenter")),
    ("presenterName", Paired("presenter")),
    (
        "PropertyName",
        NotPeople(
            "a service field the app reads or asks for; what it holds goes out under the app's own keys",
        ),
    ),
    (
        "providerDisplayName",
        NotPeople("an app, agent, bot or service's name"),
    ),
    (
        "ProviderDisplayName",
        NotPeople("an app, agent, bot or service's name"),
    ),
    (
        "ProviderName",
        NotPeople("an app, agent, bot or service's name"),
    ),
    (
        "readers",
        Identity("a message's readers, each {mri, name}: their names paired"),
    ),
    ("rename", NotPeople("an action")),
    ("roomName", NotPeople("a room")),
    ("scenarioName", NotPeople("a Copilot scenario")),
    ("sender", Paired("sender_mri")),
    (
        "Sender",
        NotPeople(
            "a service field the app reads or asks for; what it holds goes out under the app's own keys",
        ),
    ),
    ("sender_name", Paired("sender_mri")),
    (
        "SenderDisplayName",
        NotPeople("files, versions and file search: SharePoint data, not a meeting's view"),
    ),
    ("senderName", Paired("sender_mri")),
    (
        "serviceName",
        NotPeople("an app, agent, bot or service's name"),
    ),
    ("settingNames", NotPeople("settings")),
    (
        "SharedByDisplayName",
        NotPeople(
            "a service field the app reads or asks for; what it holds goes out under the app's own keys",
        ),
    ),
    ("sharePointAssetName", NotPeople("a site asset")),
    (
        "sourceAppDisplayName",
        NotPeople("an app, agent, bot or service's name"),
    ),
    (
        "sourceChannelName",
        NotPeople("a team, channel, chat, calendar, tag or folder's name"),
    ),
    ("SourceFileName", NotPeople("a file")),
    (
        "sourceTeamName",
        NotPeople("a team, channel, chat, calendar, tag or folder's name"),
    ),
    (
        "sourceUserImDisplayName",
        NotPeople(
            "a service field the app reads or asks for; what it holds goes out under the app's own keys",
        ),
    ),
    (
        "speaker",
        Bare("a recap transcript's speaker (RECAP_BARE_NAMES); an audio device elsewhere"),
    ),
    (
        "SpeakerName",
        NotPeople(
            "a service field the app reads or asks for; what it holds goes out under the app's own keys",
        ),
    ),
    ("studioName", NotPeople("an avatar studio")),
    ("suggest_translation_name", NotPeople("a language")),
    ("suggestedDisplayName", NotPeople("a tab")),
    ("surname", Paired("mri")),
    (
        "tag_name",
        NotPeople("a team, channel, chat, calendar, tag or folder's name"),
    ),
    (
        "tagname",
        NotPeople("a team, channel, chat, calendar, tag or folder's name"),
    ),
    (
        "tagName",
        NotPeople("a team, channel, chat, calendar, tag or folder's name"),
    ),
    (
        "tagNames",
        NotPeople("a team, channel, chat, calendar, tag or folder's name"),
    ),
    (
        "team_name",
        NotPeople("a team, channel, chat, calendar, tag or folder's name"),
    ),
    (
        "teamName",
        NotPeople("a team, channel, chat, calendar, tag or folder's name"),
    ),
    (
        "TeamName",
        NotPeople(
            "a service field the app reads or asks for; what it holds goes out under the app's own keys",
        ),
    ),
    (
        "teams_channel_name",
        NotPeople("a team, channel, chat, calendar, tag or folder's name"),
    ),
    (
        "teams_name",
        NotPeople("a team, channel, chat, calendar, tag or folder's name"),
    ),
    ("tenantDisplayName", NotPeople("an organization")),
    ("tenantName", NotPeople("an organization")),
    (
        "threadName",
        NotPeople("a team, channel, chat, calendar, tag or folder's name"),
    ),
    (
        "transferor",
        Identity("a call's transferor (an MRI): a token when hidden"),
    ),
    ("transferor_name", Paired("transferor_mri")),
    ("unique_name", NotPeople("your own sign-in")),
    (
        "unmasked_name",
        Shown(
            "the real name the service gives organizers and presenters only: \"Attendee (name)\"",
        ),
    ),
    ("user", NotPeople("a request's or a file's user")),
    (
        "User",
        NotPeople(
            "a service field the app reads or asks for; what it holds goes out under the app's own keys",
        ),
    ),
    (
        "userDisplayName",
        NotPeople("your own name, to an app or a room"),
    ),
    ("username", NotPeople("your own sign-in")),
    ("userPrincipalName", Paired("id")),
    (
        "UserPrincipalName",
        NotPeople(
            "a service field the app reads or asks for; what it holds goes out under the app's own keys",
        ),
    ),
    (
        "who",
        NotPeople(
            "a service field the app reads or asks for; what it holds goes out under the app's own keys",
        ),
    ),
];

/// A roster that gives a hidden attendee only as "Attendee" (the service
/// masked them for you): the masking doesn't know their real name, so it
/// must come from an identity beside it, or the bare-name rule.
fn masked_by_service() -> Mask {
    let mut r = roster("attendee");
    r[1]["name"] = json!("Attendee");
    mask_of(true, &r, ME, THREAD, "Attendee", "Attendee (%1)")
}

/// The name fields' audit's leaks (Codex), each masked though the roster
/// never gave the real name: a mention, a renamed member's new name, a chat
/// row named by its sender and its members' names, an activity whose actor
/// is an object id, a search hit's chat members, a live call's initiator.
#[test]
fn names_the_roster_never_gave_are_masked_by_their_identity() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    set(masked_by_service());
    let m = current();
    // A mention: its person rides beside the message (mentioned_people).
    let mut v = json!([{ "sender_mri": PRESENTER, "sender": "Pat Presenter",
        "html": "<p>ask <span class=\"mention\">Ann Lee</span></p>", "text": "ask Ann Lee",
        "mentioned_people": [{ "mri": ANN, "name": "Ann Lee" }] }]);
    m.scrub(&mut v, false);
    assert!(!v.to_string().contains("Ann Lee"), "{v}");
    assert_eq!(v[0]["sender"], "Pat Presenter");
    // A renamed member: the new name is theirs too.
    let mut v = json!({ "event": { "kind": "MemberRenamed", "actor": ANN, "value": "Annie Q",
        "people": [{ "mri": ANN, "name": "Ann Lee" }] },
        "text": "Ann Lee changed their display name to Annie Q." });
    m.scrub(&mut v, false);
    assert!(
        !v.to_string().contains("Annie Q") && !v.to_string().contains("Ann Lee"),
        "{v}"
    );
    // A live call's initiator (an MRI under a key that isn't an id key).
    let mut v = json!({ "liveCall": { "initiator": ANN, "initiator_name": "Ann Lee" } });
    m.scrub(&mut v, false);
    assert_eq!(v["liveCall"]["initiator_name"], "Attendee");
    assert!(
        v["liveCall"]["initiator"]
            .as_str()
            .unwrap()
            .starts_with(TOKEN)
    );
    // The chat list: a meeting chat with no topic named by its last sender,
    // and its members' names (go-to search) only those shown.
    let rows = json!([{ "id": THREAD, "topic": "", "name": "Ann Lee", "sender": "Ann Lee",
        "memberNames": ["Ann Lee", "Pat Presenter"] }]);
    let out: Value =
        serde_json::from_str(&scrub_by_chat(&rows.to_string(), "id", Some("sender"))).unwrap();
    assert_eq!(out[0]["name"], "Attendee");
    assert_eq!(out[0]["memberNames"], json!(["Pat Presenter"]));
    // An activity attributed to an object id (msGraph), not an MRI.
    let oid = ANN.trim_start_matches("8:orgid:");
    let feed = json!([{ "thread_id": THREAD, "actor_mri": oid, "actor_name": "Ann Lee",
        "title": "Ann Lee replied" }]);
    let out = scrub_by_chat(&feed.to_string(), "thread_id", None);
    assert!(!out.contains("Ann Lee") && !out.contains(oid), "{out}");
    // A search page's chat hit: its members beside their MRIs.
    let hits = json!({ "chats": [{ "thread": THREAD, "members": ["Ann Lee", "Pat Presenter"],
        "member_mris": [ANN, PRESENTER] }] });
    let out: Value = serde_json::from_str(&scrub_hits(&hits.to_string())).unwrap();
    assert_eq!(
        out["chats"][0]["members"],
        json!(["Attendee", "Pat Presenter"])
    );
    forget();
}

/// A chat's Shared tab: who shared each item is masked beside its MRI (or
/// by the bare-name rule without one), their address goes, and the item's
/// own name (a file's) stays; another chat's tab is as it was.
#[test]
fn a_meeting_chats_shared_tab_masks_who_shared() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    set(masked_by_service());
    let items = json!([
        { "kind": "file", "name": "Ann Lee notes.docx", "by_name": "Ann Lee", "by_mri": ANN, "by_smtp": "ann@contoso.com" },
        { "kind": "link", "name": "https://x", "by_name": "Ann Lee", "by_mri": "", "by_smtp": "ann@contoso.com" },
        { "kind": "file", "name": "plan.docx", "by_name": "Pat Presenter", "by_mri": PRESENTER, "by_smtp": "pat@contoso.com" }
    ]);
    let out = shared_items(THREAD, items.clone());
    assert_eq!(out[0]["by_name"], "Attendee");
    assert_eq!(out[0]["by_smtp"], "");
    assert!(out[0]["by_mri"].as_str().unwrap().starts_with(TOKEN));
    assert_eq!(out[0]["name"], "Ann Lee notes.docx");
    assert_eq!(out[1]["by_name"], "Attendee");
    assert_eq!(out[1]["by_smtp"], "");
    assert_eq!(out[2]["by_name"], "Pat Presenter");
    assert_eq!(out[2]["by_smtp"], "pat@contoso.com");
    assert_eq!(shared_items("19:other@thread.v2", items.clone()), items);
    // Published through it, and read again on a masking change.
    let files = include_str!("backend_files.rs");
    assert!(files.contains("identity_mask::shared_items(&s(\"chat\"), json!(items))"));
    let tab = include_str!("../qml/ChatSharedTab.qml");
    assert!(tab.contains(
        "function onMaskingGenerationChanged() { root.req++; root.loading = false; root.items = []"
    ));
    forget();
}

/// A file's search hit has no chat: the hidden names the session's masks
/// know are taken out of who changed or shared it.
#[test]
fn a_files_search_hit_drops_known_hidden_names() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    set(mask(true, "attendee"));
    let hits = json!({ "hits": [{ "file_name": "a.docx", "sender_name": "Ann Lee",
        "file_by": "Shared by Ann Lee", "thread": "" }] });
    let out: Value = serde_json::from_str(&scrub_hits(&hits.to_string())).unwrap();
    assert_eq!(out["hits"][0]["sender_name"], "Attendee");
    assert!(
        !out["hits"][0]["file_by"]
            .as_str()
            .unwrap()
            .contains("Ann Lee")
    );
    assert_eq!(out["hits"][0]["file_name"], "a.docx");
    forget();
}

/// Every character Unicode draws as nothing (Default_Ignorable_Code_Point:
/// an invisible separator, a bidi mark, a variation selector, a tag) inside
/// a hidden name doesn't keep it, plain or across tags; and a name written
/// with one is the same name (Codex security review).
#[test]
fn default_ignorable_characters_inside_a_name_dont_hide_it() {
    let names = vec!["Ann Lee".to_string()];
    for c in [
        '\u{2063}',
        '\u{200e}',
        '\u{202a}',
        '\u{fe0f}',
        '\u{e0041}',
        '\u{180e}',
        '\u{34f}',
    ] {
        let html = format!("<p>Hi An{c}n Lee</p>");
        let out = across_html(&html, &names, &[], "Attendee", true);
        // (The character itself may stay: it's drawn as nothing.)
        let drawn: String = out.chars().filter(|c| !invisible(*c)).collect();
        assert_eq!(drawn, "<p>Hi Attendee</p>", "U+{:04X}", c as u32);
    }
    let out = across_html("<p>Hi An&#8291;n Lee</p>", &names, &[], "Attendee", true);
    assert!(
        out.starts_with("<p>Hi Attendee") && !out.contains("Ann") && !out.contains("Lee"),
        "{out}"
    );
    assert_eq!(fold("Ann\u{2063} Lee"), fold("ann lee"));
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    set(mask(true, "attendee"));
    let mut v = json!([{ "sender_mri": PRESENTER, "text": "Thanks An\u{2063}n Lee" }]);
    current().scrub(&mut v, false);
    assert!(
        v[0]["text"]
            .as_str()
            .unwrap()
            .starts_with("Thanks Attendee"),
        "{v}"
    );
    forget();
}

/// A who-reacted list about to open from a hover doesn't open after a
/// masking change with the users it copied (Codex).
#[test]
fn a_pending_who_reacted_list_goes_on_a_masking_change() {
    let host = include_str!("../qml/MessageHost.qml");
    let at = host.find("onMaskingGenerationChanged: {").unwrap();
    assert!(host[at..at + 600].contains("whoOpenTimer.stop(); whoPending = null"));
}

/// A one-character name that isn't ASCII (a CJK name) is looked for in the
/// text, and a hidden person's mention is masked whatever its length and
/// the text around it (no word edges in CJK); Codex.
#[test]
fn one_character_names_and_mentions_are_masked() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    let mut r = roster("attendee");
    r[1]["name"] = json!("Attendee");
    set(mask_of(true, &r, ME, THREAD, "Attendee", "Attendee (%1)"));
    let mut v = json!([{ "sender_mri": PRESENTER, "sender": "Pat Presenter",
        "html": "<p><span class=\"mention\">李</span>说你好</p>", "text": "李 joined",
        "mentioned_people": [{ "mri": ANN, "name": "李" }] }]);
    current().scrub(&mut v, false);
    assert!(!v[0]["html"].as_str().unwrap().contains('李'), "{v}");
    assert!(!v[0]["text"].as_str().unwrap().contains('李'), "{v}");
    assert!(
        v[0]["html"]
            .as_str()
            .unwrap()
            .contains("<span class=\"mention\">Attendee</span>"),
        "{v}"
    );
    forget();
}

/// The fixes from Codex's review of aa0ab1e74 that live outside this
/// module: Saved, Followed, Mentions and Reminders published again from
/// what was read (a masked copy can't be unmasked); a held call's events
/// read the account from its copy for any thread; the call window lets go
/// of what it copied from the roster.
#[test]
fn copies_of_people_are_republished_or_let_go() {
    let chat = include_str!("backend_chat.rs");
    let at = chat.find("pub(crate) fn remask_chat_views()").unwrap();
    let body = &chat[at..at + 4000];
    assert!(body.contains("o.rust().channel_result_raw.clone()"));
    assert!(body.contains("o.rust().reminders_raw.clone()"));
    assert!(
        chat.contains("this.as_mut().rust_mut().channel_result_raw = (channel.clone(), outcome);")
    );
    let waiting = include_str!("call_waiting.rs");
    assert!(waiting.contains("let viewer = crate::backend::user_mri_any_thread();"));
    let qobject = include_str!("backend_qobject.rs");
    assert!(qobject.contains("*crate::backend::USER_MRI_ANY_THREAD"));
    let window = include_str!("../qml/CallWindow.qml");
    let at = window
        .find("function onMaskingGenerationChanged() {")
        .unwrap();
    assert!(window[at..at + 400].contains("meetingReport.close()"));
    assert!(window[at..at + 400].contains("win.breakoutNames = n"));
    // A private chat tab with someone now hidden closes; one being made
    // doesn't open (Codex security review).
    assert!(
        window[at..at + 1200]
            .contains("if (t.members.some(m => hidden(m.id))) win.closePrivateTab(t.threadId)")
    );
    assert!(window[at..at + 1200].contains("win.pendingPrivateChat = null"));
}

/// Every view that names people is published again, on a masking change,
/// from what was read (a raw copy) or rebuilt, never from its own masked
/// property: a masked copy can't be unmasked when the masking loosens
/// (Codex: the quick views and Reminders were).
#[test]
fn every_people_view_is_republished_from_what_was_read() {
    let backend = include_str!("backend.rs");
    let calling = include_str!("backend_calling.rs");
    let chat = include_str!("backend_chat.rs");
    let all = body(backend, "pub(crate) fn republish_people_views()")
        + &body(calling, "pub(crate) fn republish_call_views()")
        + &body(chat, "pub(crate) fn remask_chat_views()");
    for (p, _) in PEOPLE {
        // (A profile card is never unmasked: one for someone now hidden
        // becomes the hidden one, and a card is opened again to show more.)
        if p == "profile_card_json" {
            continue;
        }
        assert!(
            !all.contains(&format!(".{p}().to_string()")) && !all.contains(&format!("rust().{p}.")),
            "{p} is published again from its own masked copy"
        );
    }
}

/// The QML that keeps what a signal naming people brought (an answer, a
/// bubble) and doesn't let go of it on a masking change: none of a
/// meeting's people, by why.
const SIGNAL_RECEIVERS: [(&str, &str); 35] = [
    (
        "Avatar.qml",
        "a name looked up by the avatar's id: person_name refuses a hidden person's, and a hidden person's id is a token",
    ),
    ("AttachMenu.qml", "the attach menu's files"),
    ("AudioRecapPlayer.qml", "a recap's audio stream"),
    ("CloudAttach.qml", "files"),
    ("CloudPicker.qml", "files and the directory"),
    (
        "ComposeBox.qml",
        "mention suggestions, masked when answered, asked again as you type, in a popup the masking's one path closes",
    ),
    ("ContactSyncQrDialog.qml", "your contact sync code"),
    ("ContextlessDialog.qml", "an app's places"),
    ("CopilotPane.qml", "Copilot's chat"),
    ("CreateFiles.qml", "new files"),
    ("DetailsPane.qml", "a file's details"),
    (
        "EventPeoplePicker.qml",
        "the directory, for an event you organize",
    ),
    ("EventsView.qml", "the Teams events you organize"),
    ("FileActions.qml", "files"),
    ("FileCardMenu.qml", "a file card"),
    ("FilePreview.qml", "a file"),
    ("FileViewer.qml", "a file"),
    ("LoopAccessPopover.qml", "a Loop page's access"),
    ("LoopChromeBar.qml", "Loop places"),
    ("OdspCopilotPane.qml", "a file's Copilot"),
    (
        "PeoplePane.qml",
        "the invite search (the directory) and a number's person",
    ),
    ("PeopleView.qml", "your contacts"),
    ("PersonalCloudPicker.qml", "your files"),
    ("PersonalFilesTab.qml", "your files"),
    ("PersonalPhotosTab.qml", "your photos"),
    ("ProfilePictureDialog.qml", "your own picture"),
    ("RecapShareDialog.qml", "the directory, to share a recap"),
    ("RecapTemplateEditor.qml", "your summary templates"),
    (
        "RecapWindow.qml",
        "a recap, loaded again through the masking by its chat window (reloadForMasking)",
    ),
    ("ReportUserDialog.qml", "your report's answer"),
    ("SearchView.qml", "Copilot search"),
    ("ShareFileDialog.qml", "a file's sharing"),
    (
        "StyleMyRoomView.qml",
        "Style my room's own answers: generated pictures and a saved background's id",
    ),
    ("ThumbFeed.qml", "file thumbnails"),
    ("VideoEffectsState.qml", "video effects"),
];

/// Every QML file that receives a signal naming people (PEOPLE_SIGNALS)
/// lets go of what it kept on a masking change (a maskingGeneration
/// handler), or is listed in SIGNAL_RECEIVERS with why it keeps none of a
/// meeting's people. A new receiver fails here until it does either.
#[test]
fn every_people_signals_receiver_lets_go_on_a_masking_change() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("qml");
    let mut receivers = std::collections::BTreeSet::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let file = path.file_name().unwrap().to_string_lossy().to_string();
        if !file.ends_with(".qml") || file.starts_with("Harness") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        for s in PEOPLE_SIGNALS {
            let camel: String = s
                .split('_')
                .map(|w| w[..1].to_ascii_uppercase() + &w[1..])
                .collect();
            if text.contains(&format!("function on{camel}("))
                && !text.contains("MaskingGenerationChanged")
            {
                receivers.insert(file.clone());
            }
        }
    }
    let listed: std::collections::BTreeSet<String> = SIGNAL_RECEIVERS
        .iter()
        .map(|(f, _)| f.to_string())
        .collect();
    let new: Vec<_> = receivers.difference(&listed).collect();
    assert!(
        new.is_empty(),
        "receivers of people signals that keep what they got: {new:?}"
    );
    let gone: Vec<_> = listed.difference(&receivers).collect();
    assert!(
        gone.is_empty(),
        "SIGNAL_RECEIVERS lists files that no longer need it: {gone:?}"
    );
    assert!(SIGNAL_RECEIVERS.iter().all(|(_, why)| !why.is_empty()));
}

/// How a QML copy of a person (a property or a field a file assigns, not a
/// binding) stays as the meeting allows (TASK-0898: by file and property).
#[derive(Debug)]
enum QmlCopy {
    /// The file's masking handler (a maskingGeneration handler, or a
    /// function it calls) lets go of it: the handler holds this code.
    LetGo(&'static str, &'static str),
    /// Another file's masking handler does: that file, and the code there.
    LetGoBy(&'static str, &'static str, &'static str),
    /// It lives in a popup the masking's one path closes when it hides more
    /// (ost_close_popups_for_masking): each copy of it is made inside one,
    /// or into one by its id.
    InPopup(&'static str),
    /// It is copied into an instance of this popup type the file has (one
    /// reached through a property or a function, not an id).
    InPopupOf(&'static str, &'static str),
    /// It is copied again from a view published through the masking.
    Reloaded(&'static str),
    /// Not a meeting's people.
    NotMeeting(&'static str),
}
use QmlCopy::*;

/// Whether a property or field named `k` looks like it holds a person's
/// name.
fn qml_name_like(k: &str) -> bool {
    const WORDS: [&str; 41] = [
        "owner",
        "speaker",
        "from",
        "author",
        "organizer",
        "sender",
        "user",
        "users",
        "who",
        "typing",
        "reader",
        "readers",
        "by",
        "attendee",
        "attendees",
        "participant",
        "participants",
        "people",
        "person",
        "persons",
        "member",
        "members",
        "mentioned",
        "assignee",
        "actor",
        "creator",
        "inviter",
        "initiator",
        "presenter",
        "presenters",
        "transferor",
        "originator",
        "caller",
        "callee",
        "peer",
        "roster",
        "invitees",
        "contacts",
        "contact",
        "speakers",
        "fetched",
    ];
    const ENDS: [&str; 10] = [
        "people",
        "members",
        "users",
        "person",
        "readers",
        "speakers",
        "attendees",
        "participants",
        "invitees",
        "roster",
    ];
    let l = k.to_ascii_lowercase();
    l.ends_with("name")
        || l.ends_with("names")
        || WORDS.contains(&l.as_str())
        || ENDS.iter().any(|e| l.ends_with(e))
}

/// `src` (a QML file) with its comments out and its strings emptied (their
/// quotes kept), each line where it was: a quote or apostrophe string ends
/// at its line's end (one in a regular expression takes no more). A
/// template literal keeps its `${…}` expressions, which are code (a
/// person's field can be copied there: Codex).
fn qml_code(src: &str) -> String {
    let b = src.as_bytes();
    let lines = |from: usize, to: usize| b[from..to].iter().filter(|&&c| c == b'\n').count();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < b.len() {
        if src[i..].starts_with("//") {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else if src[i..].starts_with("/*") {
            let end = src[i + 2..].find("*/").map_or(b.len(), |e| i + 2 + e + 2);
            out.extend(std::iter::repeat_n('\n', lines(i, end)));
            i = end;
        } else if b[i] == b'`' {
            out.push('`');
            let mut j = i + 1;
            while j < b.len() && b[j] != b'`' {
                if b[j] == b'\\' {
                    j += 2;
                } else if b[j] == b'\n' {
                    out.push('\n');
                    j += 1;
                } else if b[j] == b'$' && b.get(j + 1) == Some(&b'{') {
                    let start = j + 2;
                    let mut depth = 0;
                    let mut k = start;
                    while k < b.len() {
                        match b[k] {
                            b'{' => depth += 1,
                            b'}' if depth == 0 => break,
                            b'}' => depth -= 1,
                            _ => {}
                        }
                        k += 1;
                    }
                    out.push_str("${");
                    out.push_str(&src[start..k]);
                    out.push('}');
                    j = k + 1;
                } else {
                    j += 1;
                }
            }
            out.push('`');
            i = (j + 1).min(b.len());
        } else if matches!(b[i], b'"' | b'\'') {
            let q = b[i];
            let mut j = i + 1;
            while j < b.len() && b[j] != q && (q == b'`' || b[j] != b'\n') {
                j += if b[j] == b'\\' { 2 } else { 1 };
            }
            let j = j.min(b.len());
            out.push(q as char);
            out.extend(std::iter::repeat_n('\n', lines(i, j)));
            out.push(q as char);
            i = if j < b.len() && b[j] == q { j + 1 } else { j };
        } else {
            let c = src[i..].chars().next().unwrap_or(' ');
            out.push(c);
            i += c.len_utf8();
        }
    }
    out
}

/// `v` up to the end of its statement: a `;` outside brackets, the bracket
/// that closes around it, or a line end where the expression doesn't go on
/// (before anything, after a line ending in an operator, or before a line
/// starting with one, it does: `x =\n    p.name`; Codex).
fn qml_statement(v: &str) -> &str {
    const ENDS: [char; 17] = [
        '=', '+', '-', '*', '/', '%', '?', ':', '|', '&', ',', '(', '[', '{', '!', '<', '>',
    ];
    const STARTS: [&str; 11] = [".", "?", ":", "||", "&&", "+", "-", "*", "/", "%", ","];
    let mut depth = 0i32;
    for (i, c) in v.char_indices() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth == 0 => return &v[..i],
            ')' | ']' | '}' => depth -= 1,
            ';' if depth == 0 => return &v[..i],
            '\n' if depth == 0 => {
                let so_far = v[..i].trim();
                let next = v[i + 1..].trim_start_matches([' ', '\t']);
                if !so_far.is_empty()
                    && !so_far.ends_with(ENDS)
                    && !STARTS.iter().any(|s| next.starts_with(s))
                {
                    return &v[..i];
                }
            }
            _ => {}
        }
    }
    v
}

/// The first identifier of the member chain that ends at byte `end` of
/// `code` (`rooms` for `.participants` in `rooms[i].participants`).
fn qml_chain_root(code: &str, end: usize) -> &str {
    let b = code.as_bytes();
    let mut i = end;
    while i > 0 {
        let c = b[i - 1];
        if c == b']' {
            let mut depth = 0;
            while i > 0 {
                i -= 1;
                if b[i] == b']' {
                    depth += 1;
                } else if b[i] == b'[' {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
            }
        } else if c.is_ascii_alphanumeric() || c == b'_' || c == b'.' {
            i -= 1;
        } else {
            break;
        }
    }
    let rest = &code[i..];
    let len = rest
        .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .unwrap_or(rest.len());
    &rest[..len]
}

/// One QML copy of a person: the property or field (`a.b` as written,
/// without `root.` or `parent.`), its line, and whether it is made inside a
/// popup.
#[derive(Debug)]
struct QmlSite {
    key: String,
    line: usize,
    in_popup: bool,
}

/// The patterns QML copies are found with.
struct QmlScan {
    decl: regex::Regex,
    func: regex::Regex,
    arrow: regex::Regex,
    assign: regex::Regex,
    push: regex::Regex,
    id: regex::Regex,
    object: regex::Regex,
    person: regex::Regex,
    model: regex::Regex,
    constant: regex::Regex,
    ident: regex::Regex,
    declared_too: regex::Regex,
}

impl QmlScan {
    fn new() -> Self {
        let re = |p: &str| regex::Regex::new(p).unwrap();
        QmlScan {
            decl: re(r"^(?:const|let|var)\s+(\{[^}]*\}|\[[^\]]*\]|[A-Za-z_]\w*)"),
            func: re(r"^function\s*\w*\s*\(([^)]*)\)"),
            arrow: re(r"^(?:\(([\w\s,]*)\)|([A-Za-z_]\w*))\s*=>\s*(\{?)"),
            assign: re(r"^([A-Za-z_][\w.]*)(\[[^\]\n]*\])?\s*="),
            push: re(r"^([A-Za-z_][\w.]*)\.push\("),
            id: re(r"^id\s*:\s*([A-Za-z_]\w*)"),
            object: re(r"(?:^|[^\w.])([A-Z]\w*(?:\.[A-Z]\w*)*)\s*$"),
            // A person's own fields, and the models that list people
            // (value-based: whatever the property is called).
            person: re(
                r"\.(name|displayName|display_name|sender_name|senderName|mri|email|upn|user_mri|sender_mri|imageUrl|image_url|photo|photo_url|avatar)\b",
            ),
            model: re(
                r"(?i)\b(roster|rosterJson|roster_json|participants|members|attendees|invitees|people)\b",
            ),
            constant: re(
                r#"^\s*(""|null|undefined|true|false|-?\d[\d.]*|\[\s*\]|\(?\{\s*\}\)?)\s*\)?\s*$"#,
            ),
            ident: re(r"[A-Za-z_]\w*"),
            declared_too: re(r"^\s*([A-Za-z_]\w*)\s*=([^=]|$)"),
        }
    }

    /// Every copy of a person `src` (a QML file) makes: an assignment (not
    /// a binding, a declaration or a comparison) or a `push` into a
    /// property or field (not a function's own variable) whose name looks
    /// like a person's, or of a value that reads a person's fields or a
    /// model of people. `popups`: the popup types.
    fn sites(&self, src: &str, popups: &std::collections::BTreeSet<String>) -> Vec<QmlSite> {
        let code = qml_code(src);
        let b = code.as_bytes();
        let names = |s: &str| -> Vec<String> {
            self.ident
                .find_iter(s)
                .map(|m| m.as_str().to_string())
                .collect()
        };
        // Each open block's own variables and, for a QML object, its type.
        let mut scopes: Vec<(std::collections::BTreeSet<String>, Option<String>)> =
            vec![Default::default()];
        let mut pending: std::collections::BTreeSet<String> = Default::default();
        let mut line_locals: std::collections::BTreeSet<String> = Default::default();
        let mut ids: std::collections::BTreeMap<String, String> = Default::default();
        let mut found: Vec<(String, usize, bool)> = Vec::new();
        let breaks: Vec<usize> = code.match_indices('\n').map(|(at, _)| at).collect();
        let line_of = |at: usize| breaks.partition_point(|&n| n < at) + 1;
        let mut i = 0;
        while i < b.len() {
            let c = b[i];
            let starts_word = i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_');
            let rest = &code[i..];
            if c == b'\n' {
                line_locals.clear();
                i += 1;
                continue;
            }
            if c == b'{' {
                let line_start = code[..i].rfind('\n').map_or(0, |n| n + 1);
                let object = self
                    .object
                    .captures(&code[line_start..i])
                    .map(|m| m[1].rsplit('.').next().unwrap_or_default().to_string());
                scopes.push((std::mem::take(&mut pending), object));
                i += 1;
                continue;
            }
            if c == b'}' {
                if scopes.len() > 1 {
                    scopes.pop();
                }
                i += 1;
                continue;
            }
            if !starts_word || !(c.is_ascii_alphabetic() || c == b'_' || c == b'(') {
                i += rest.chars().next().map_or(1, char::len_utf8);
                continue;
            }
            let local =
                |root: &str, scopes: &[(std::collections::BTreeSet<String>, Option<String>)]| {
                    scopes.iter().any(|(s, _)| s.contains(root)) || line_locals.contains(root)
                };
            if let Some(m) = self.decl.captures(rest)
                && !code[..i].trim_end().ends_with("property")
            {
                let mut declared = names(&m[1]);
                // (And the names after it in the same declaration: `a = 1, b = 2`.)
                let tail = qml_statement(&rest[m[0].len()..]);
                let mut depth = 0;
                for (j, ch) in tail.char_indices() {
                    match ch {
                        '(' | '[' | '{' => depth += 1,
                        ')' | ']' | '}' => depth -= 1,
                        ',' if depth == 0 => {
                            if let Some(n) = self.declared_too.captures(&tail[j + 1..]) {
                                declared.push(n[1].to_string());
                            }
                        }
                        _ => {}
                    }
                }
                if let Some(top) = scopes.last_mut() {
                    top.0.extend(declared);
                }
                i += m[0].len();
                continue;
            }
            if let Some(m) = self.func.captures(rest) {
                pending = names(&m[1]).into_iter().collect();
                i += m[0].len();
                continue;
            }
            if let Some(m) = self.arrow.captures(rest) {
                let params = names(m.get(1).or(m.get(2)).map_or("", |p| p.as_str()));
                if m[3].is_empty() {
                    line_locals.extend(params);
                    i += m[0].len();
                } else {
                    pending = params.into_iter().collect();
                    i += m[0].len() - 1;
                }
                continue;
            }
            if let Some(m) = self.id.captures(rest)
                && let Some((_, Some(object))) = scopes.last()
                && (i == 0 || b[i - 1] != b'.')
            {
                ids.insert(m[1].to_string(), object.clone());
                i += m[0].len();
                continue;
            }
            let prev = if i > 0 { b[i - 1] } else { b' ' };
            let in_popup = scopes
                .iter()
                .any(|(_, o)| o.as_ref().is_some_and(|o| popups.contains(o)));
            let key = |target: &str| {
                target
                    .strip_prefix("root.")
                    .or_else(|| target.strip_prefix("parent."))
                    .unwrap_or(target)
                    .to_string()
            };
            let root_of = |target: &str| -> String {
                if matches!(prev, b'.' | b']') {
                    qml_chain_root(&code, i).to_string()
                } else {
                    target.split('.').next().unwrap_or_default().to_string()
                }
            };
            if let Some(m) = self.assign.captures(rest)
                && !matches!(code.as_bytes().get(i + m[0].len()), Some(b'=' | b'>'))
            {
                let target = &m[1];
                let before = &code[code[..i].rfind('\n').map_or(0, |n| n + 1)..i];
                let declared = {
                    let t: Vec<&str> = before.split_whitespace().collect();
                    t.last() == Some(&"property") || (t.len() >= 2 && t[t.len() - 2] == "property")
                };
                let last = target.rsplit('.').next().unwrap_or_default();
                if !matches!(prev, b'=' | b'!' | b'<' | b'>')
                    && !declared
                    && !local(&root_of(target), &scopes)
                    && !last.is_empty()
                    && !last.as_bytes()[0].is_ascii_digit()
                {
                    let value = qml_statement(&rest[m[0].len()..]);
                    if !self.constant.is_match(value)
                        && (qml_name_like(last)
                            || self.person.is_match(value)
                            || self.model.is_match(value))
                    {
                        found.push((key(target), line_of(i), in_popup));
                    }
                }
                i += m[0].len();
                continue;
            }
            if let Some(m) = self.push.captures(rest) {
                let target = &m[1];
                if !local(&root_of(target), &scopes) {
                    let arg = qml_statement(&rest[m[0].len() - 1..]);
                    if self.person.is_match(arg)
                        || self.model.is_match(arg)
                        || qml_name_like(target.rsplit('.').next().unwrap_or_default())
                    {
                        found.push((key(target), line_of(i), in_popup));
                    }
                }
                i += m[0].len();
                continue;
            }
            let len = rest
                .find(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
                .unwrap_or(rest.len());
            i += len.max(1);
        }
        // (A copy into a popup by its id: the id may be declared further
        // down.)
        found
            .into_iter()
            .map(|(key, line, in_popup)| {
                let head = key.split('.').next().unwrap_or_default();
                let by_id = key.contains('.') && ids.get(head).is_some_and(|t| popups.contains(t));
                QmlSite {
                    key,
                    line,
                    in_popup: in_popup || by_id,
                }
            })
            .collect()
    }
}

/// The QML types that are popups: Qt's, and every file whose root object
/// is one (`files`: each file's type and its source).
fn qml_popup_types(files: &[(String, String)]) -> std::collections::BTreeSet<String> {
    let root = regex::Regex::new(r"(?m)^([A-Z][\w.]*)\s*\{").unwrap();
    let roots: Vec<(String, String)> = files
        .iter()
        .filter_map(|(t, src)| {
            let code = qml_code(src);
            let r = root.captures(&code)?;
            Some((
                t.clone(),
                r[1].rsplit('.').next().unwrap_or_default().to_string(),
            ))
        })
        .collect();
    let mut popups: std::collections::BTreeSet<String> =
        ["Popup", "Menu", "Dialog", "Drawer", "ToolTip"]
            .into_iter()
            .map(String::from)
            .collect();
    loop {
        let more: Vec<String> = roots
            .iter()
            .filter(|(t, r)| !popups.contains(t) && popups.contains(r))
            .map(|(t, _)| t.clone())
            .collect();
        if more.is_empty() {
            return popups;
        }
        popups.extend(more);
    }
}

/// The code a QML file runs on a masking change (comments out): its
/// maskingGeneration handlers' bodies and the bodies of the functions they
/// call.
fn qml_masking_handlers(src: &str) -> String {
    let code = qml_code(src);
    let body_at = |open: usize| -> &str {
        let mut depth = 0;
        for (j, c) in code[open..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return &code[open..open + j + 1];
                    }
                }
                _ => {}
            }
        }
        &code[open..]
    };
    let mut out = String::new();
    for (at, _) in code.match_indices("MaskingGenerationChanged") {
        if let Some(open) = code[at..].find('{') {
            out.push_str(body_at(at + open));
        }
    }
    let called = regex::Regex::new(r"(\w+)\(").unwrap();
    let mut more = String::new();
    for m in called.captures_iter(&out) {
        let head = format!("function {}(", &m[1]);
        if let Some(at) = code.find(&head)
            && let Some(open) = code[at..].find('{')
        {
            more.push_str(body_at(at + open));
        }
    }
    out + &more
}

/// Every QML copy of a person (a property or field it assigns a name, an
/// MRI, an email or a photo, or a model of people, whatever it's called)
/// is classified by file and property (QML_NAME_COPIES): it lets go on a
/// masking change, lives in a popup the one path closes, is copied again
/// from a masked view, or holds none of a meeting's people. A new one fails
/// here until classified (TASK-0898).
#[test]
fn every_qml_copy_of_names_is_classified() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("qml");
    let mut files: Vec<(String, String)> = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let file = path.file_name().unwrap().to_string_lossy().to_string();
        if let Some(t) = file.strip_suffix(".qml") {
            files.push((t.to_string(), std::fs::read_to_string(&path).unwrap()));
        }
    }
    let popups = qml_popup_types(&files);
    let scan = QmlScan::new();
    let mut found: std::collections::BTreeMap<(String, String), Vec<QmlSite>> = Default::default();
    for (t, src) in &files {
        if t.starts_with("Harness") {
            continue;
        }
        for site in scan.sites(src, &popups) {
            found
                .entry((format!("{t}.qml"), site.key.clone()))
                .or_default()
                .push(site);
        }
    }
    let mut listed: std::collections::BTreeMap<(String, String), &QmlCopy> = Default::default();
    let source = |f: &str| {
        &files
            .iter()
            .find(|(t, _)| format!("{t}.qml") == f)
            .unwrap()
            .1
    };
    for (f, keys, class) in &QML_OPAQUE_COPIES {
        let code = qml_code(source(f));
        for k in *keys {
            let assigned =
                regex::Regex::new(&format!(r"(?:^|[^\w.])(?:\w+\.)?{k}\s*=[^=>]")).unwrap();
            assert!(
                assigned.is_match(&code),
                "{f}: {k} is no longer assigned there"
            );
            assert!(
                !found.contains_key(&(f.to_string(), k.to_string())),
                "{f}: {k}: the scanner finds it now; move it to QML_NAME_COPIES"
            );
            listed.insert((f.to_string(), k.to_string()), class);
        }
    }
    for (f, keys, class) in &QML_NAME_COPIES {
        for k in *keys {
            assert!(
                listed
                    .insert((f.to_string(), k.to_string()), class)
                    .is_none(),
                "{f}: {k} listed twice"
            );
        }
    }
    let new: Vec<_> = found
        .iter()
        .filter(|(k, _)| !listed.contains_key(*k))
        .map(|((f, k), sites)| format!("{f}:{} {k}", sites[0].line))
        .collect();
    assert!(
        new.is_empty(),
        "QML copies of people not classified in QML_NAME_COPIES: {new:?}"
    );
    let opaque: std::collections::BTreeSet<(String, String)> = QML_OPAQUE_COPIES
        .iter()
        .flat_map(|(f, keys, _)| keys.iter().map(|k| (f.to_string(), k.to_string())))
        .collect();
    let gone: Vec<_> = listed
        .keys()
        .filter(|k| !found.contains_key(*k) && !opaque.contains(*k))
        .collect();
    assert!(
        gone.is_empty(),
        "QML_NAME_COPIES lists copies no longer made: {gone:?}"
    );
    for ((f, k), class) in &listed {
        match class {
            LetGo(code, why) => assert!(
                !why.is_empty() && qml_masking_handlers(source(f)).contains(code),
                "{f}: {k}: its masking handler doesn't hold {code:?}"
            ),
            LetGoBy(other, code, why) => assert!(
                !why.is_empty() && qml_masking_handlers(source(other)).contains(code),
                "{f}: {k}: {other}'s masking handler doesn't hold {code:?}"
            ),
            InPopup(why) => {
                let outside: Vec<usize> = found[&(f.clone(), k.clone())]
                    .iter()
                    .filter(|s| !s.in_popup)
                    .map(|s| s.line)
                    .collect();
                assert!(
                    !why.is_empty() && outside.is_empty(),
                    "{f}: {k} is copied outside a popup at lines {outside:?}"
                );
            }
            InPopupOf(popup, why) => assert!(
                !why.is_empty()
                    && popups.contains(*popup)
                    && qml_code(source(f)).contains(&format!("{popup} {{")),
                "{f}: {k}: no {popup} popup there"
            ),
            Reloaded(why) | NotMeeting(why) => assert!(!why.is_empty()),
        }
    }
}

/// The QML copy audit's scanner, red-drilled: a copy made under any name
/// from a person's fields is found, a function's own variable and a
/// binding aren't, and a copy inside a popup is known as one (TASK-0898).
#[test]
fn the_qml_copy_scanner_finds_copies_by_value_and_scope() {
    let popups: std::collections::BTreeSet<String> =
        ["Popup".to_string(), "MenuPopup".to_string()].into();
    let scan = QmlScan::new();
    let src = r#"
Item {
    id: root
    property var stash: null
    property var label: ""
    // stash = p.name (a comment)
    function keep(p) {
        root.stash = { who: p.displayName }
        const mine = p.name; let a = 1, other = p.mri
        other = p.name
        label = "x = p.name"
        tally.push({ id: p.mri })
        root.held2 =
            p.displayName
        root.joined = others
            .map(o => o.name)
        root.labelled = `${p.displayName} (${p.email})`
    }
    readonly property string bound: someone.name
    onPicked: p => box.title = p.name
    MenuPopup {
        id: menu
        property var held: null
        function show(p) { held = p.email }
    }
    function open(p) { menu.who = p }
}
"#;
    let sites: Vec<(String, bool)> = scan
        .sites(src, &popups)
        .into_iter()
        .map(|s| (s.key, s.in_popup))
        .collect();
    assert_eq!(
        sites,
        [
            ("stash".to_string(), false),
            ("tally".to_string(), false),
            ("held2".to_string(), false),
            ("joined".to_string(), false),
            ("labelled".to_string(), false),
            ("box.title".to_string(), false),
            ("held".to_string(), true),
            ("menu.who".to_string(), true),
        ]
    );
    assert!(qml_name_like("organizerName") && qml_name_like("who") && !qml_name_like("count"));
    let handler = "Item {\n    Connections { function onMaskingGenerationChanged() { root.reset() } }\n    function reset() { cache = [] }\n    function other() { kept = 1 }\n}\n";
    let code = qml_masking_handlers(handler);
    assert!(code.contains("cache = []") && !code.contains("kept = 1"));
}

/// A masking that hides more than before closes every open popup in every
/// window through one native path (but those that keep: keepOnMasking);
/// one that only learns a new attendee's name doesn't.
#[test]
fn a_tightening_closes_every_popup_through_one_path() {
    let r = roster("attendee");
    let attendee = mask_of(true, &r, ME, THREAD, "Attendee", "Attendee (%1)");
    let presenter = mask_of(
        true,
        &roster("presenter"),
        ME,
        THREAD,
        "Attendee",
        "Attendee (%1)",
    );
    assert!(tightens(None, &attendee));
    assert!(tightens(Some(&presenter), &attendee), "a demotion");
    assert!(!tightens(Some(&attendee), &presenter), "a promotion");
    assert!(!tightens(Some(&attendee), &attendee));
    // Someone shown as they are, now hidden.
    let mut r2 = roster("attendee");
    r2[3]["identity_masked"] = json!(true);
    let hidden = mask_of(true, &r2, ME, THREAD, "Attendee", "Attendee (%1)");
    assert!(tightens(Some(&attendee), &hidden));
    // The one path: taken where every view is published again.
    let backend = include_str!("backend.rs");
    let republish = body(backend, "pub(crate) fn republish_people_views()");
    assert!(republish.contains("if identity_mask::take_tightened() {"));
    assert!(republish.contains("ost_close_popups_for_masking()"));
    let native = include_str!("native.cpp");
    assert!(native.contains("extern \"C\" int ost_close_popups_for_masking() noexcept"));
    assert!(native.contains("o->property(\"keepOnMasking\").toBool()"));
}

/// Every QML copy of a person, by file and property, and how it stays as
/// the meeting allows (every_qml_copy_of_names_is_classified; TASK-0898).
const QML_NAME_COPIES: [(&str, &[&str], QmlCopy); 131] = [
    (
        "AddMembersDialog.qml",
        &["channelName", "teamName"],
        NotMeeting("the team or channel you add to"),
    ),
    (
        "AddMembersDialog.qml",
        &["staged", "dlg.members", "dlg.results", "dlg.staged"],
        NotMeeting("a team's or channel's members and the directory's people you add"),
    ),
    (
        "AdmitSuspectedDialog.qml",
        &["personName"],
        InPopup("a lobby person to admit"),
    ),
    (
        "AttendanceView.qml",
        &["minAttendees"],
        NotMeeting("an attendance filter's number"),
    ),
    (
        "AudioFlyout.qml",
        &["speaker"],
        NotMeeting("an audio device"),
    ),
    (
        "AudioSettingsPane.qml",
        &["speaker"],
        NotMeeting("an audio device"),
    ),
    (
        "AudioTestDialog.qml",
        &["speaker"],
        NotMeeting("an audio device"),
    ),
    (
        "Avatar.qml",
        &["lookedUpName"],
        Reloaded(
            "looked up by the avatar's id from the session's names, again when they change (personNameReady); a hidden person's id is a token, so none is found",
        ),
    ),
    (
        "AvatarHost.qml",
        &["host.items"],
        NotMeeting("the Avatars app's avatars"),
    ),
    (
        "BreakoutRoomsPane.qml",
        &["settingsForm.managers"],
        Reloaded(
            "the room managers' ids only; their names are read from the masked roster (nameOf)",
        ),
    ),
    (
        "BreakoutSettingsDialog.qml",
        &["managers"],
        InPopup("the room managers an organizer picks (ids)"),
    ),
    (
        "BreakoutTab.qml",
        &["roomText.title", "roomText.initial", "deleteRoomAsk.title"],
        NotMeeting("a breakout room's name"),
    ),
    (
        "CalendarView.qml",
        &[
            "form.targetCalendars",
            "groupEdit",
            "from",
            "oofDialog.from",
            "meetNameRef.text",
        ],
        NotMeeting("calendars, groups, dates and a meeting's title"),
    ),
    (
        "CallHealthPane.qml",
        &["page"],
        NotMeeting("a call health page"),
    ),
    (
        "CallWindow.qml",
        &["breakoutNames", "win.breakoutNames"],
        LetGo(
            "win.breakoutNames = n",
            "the breakout rooms' names for people, made again from the masked roster",
        ),
    ),
    (
        "CallWindow.qml",
        &["privateTabs"],
        LetGo(
            "win.closePrivateTab(t.threadId)",
            "a private chat naming someone now hidden closes",
        ),
    ),
    (
        "CallWindow.qml",
        &["pendingPrivateChat"],
        LetGo(
            "win.pendingPrivateChat = null",
            "a private chat still being made with someone now hidden doesn't open",
        ),
    ),
    (
        "CallWindow.qml",
        &[
            "meetingReport.people",
            "meetingReport.organizer",
            "meetingReport.person",
        ],
        LetGo(
            "meetingReport.people = []; meetingReport.person = null; meetingReport.organizer = \"\"",
            "Report a concern closes and lets go of its people",
        ),
    ),
    (
        "CallWindow.qml",
        &[
            "spotlightAsk.who",
            "tileMenu.who",
            "roleAsk.who",
            "roleAsk.whoName",
        ],
        InPopup("the person a spotlight ask, a tile's menu or a role change is about"),
    ),
    (
        "CallWindow.qml",
        &["roomText.title", "roomText.initial", "deleteRoomAsk.title"],
        NotMeeting("a breakout room's name"),
    ),
    (
        "CallWindow.qml",
        &["win.transferringTo", "transferringTo"],
        NotMeeting("a 1:1 call's consulted person (a call, not a meeting)"),
    ),
    (
        "CallsView.qml",
        &["sending"],
        NotMeeting("your own quick message to a call history row's person or chat (0.6.1)"),
    ),
    (
        "CameraSettingsDialog.qml",
        &["cameraName"],
        NotMeeting("a camera"),
    ),
    (
        "CaptionsSettingsMenu.qml",
        &["languageMenu.items"],
        NotMeeting("caption languages"),
    ),
    (
        "CastWindow.qml",
        &["room"],
        NotMeeting("a room device to cast to"),
    ),
    ("ChannelAgentToast.qml", &["teamName"], NotMeeting("a team")),
    (
        "ChannelAudiencePopover.qml",
        &["people"],
        NotMeeting("a channel's audience"),
    ),
    (
        "ChannelEditDialog.qml",
        &["name", "dlg.name"],
        NotMeeting("a channel"),
    ),
    (
        "ChannelEmailDialog.qml",
        &["dlg.allowed", "dlg.domains"],
        NotMeeting("a channel's email settings"),
    ),
    ("ChannelFiles.qml", &["trail"], NotMeeting("a folder trail")),
    (
        "ChannelMeetingsPane.qml",
        &["pane.roster", "pane.organizer", "personList.currentIndex"],
        NotMeeting("a channel's meeting organizers (a filter you choose)"),
    ),
    (
        "ChannelMenu.qml",
        &["leaveDialog.lastOwner"],
        NotMeeting("whether you're a team's last owner"),
    ),
    ("ChannelPageTab.qml", &["pageName"], NotMeeting("a page")),
    (
        "ChannelPosts.qml",
        &["rattach.context"],
        Reloaded(
            "the chat's last three messages as it shows them (masked), read again each time the attach menu opens",
        ),
    ),
    (
        "ChannelWindow.qml",
        &["compose.quote"],
        NotMeeting("a channel post's quote (a channel's posts, not a meeting chat)"),
    ),
    (
        "ChatKeysTest.qml",
        &["community"],
        NotMeeting("a test's community"),
    ),
    (
        "ChatList.qml",
        &["drag"],
        NotMeeting("a chat row being dragged, as the chat list shows it"),
    ),
    (
        "ChatList.qml",
        &["chatReport.people"],
        InPopupOf(
            "MeetingReportDialog",
            "a meeting chat's people for Report a concern, as the masking publishes them",
        ),
    ),
    (
        "ChatList.qml",
        &["channelMenu.teamName"],
        NotMeeting("a team"),
    ),
    (
        "ClipEffectPanels.qml",
        &["fx.backdrop"],
        NotMeeting("a video clip's backdrop"),
    ),
    (
        "CloudAttach.qml",
        &["pending"],
        NotMeeting("files being attached"),
    ),
    (
        "CloudPicker.qml",
        &[
            "trail",
            "dlg.trail",
            "dlg.rows",
            "dlg.people",
            "dlg.mediaNames",
            "dlg.openWhenListed",
        ],
        NotMeeting("files and the directory"),
    ),
    (
        "ComposeBox.qml",
        &["rosterFound"],
        NotMeeting(
            "a team's or channel's roster for @ suggestions (eventsRequest mentionPeople), not a meeting's",
        ),
    ),
    (
        "ComposeBox.qml",
        &["editFiles"],
        NotMeeting("your own message's files, being edited"),
    ),
    (
        "ComposeBox.qml",
        &["editLoop", "editLocalFiles"],
        NotMeeting("a Loop component or files"),
    ),
    (
        "ComposeBox.qml",
        &["input.cursorPosition", "current"],
        NotMeeting("a cursor position and a list's index"),
    ),
    (
        "ComposeBox.qml",
        &["botMenu"],
        NotMeeting("a bot's commands"),
    ),
    (
        "ConnectorCard.qml",
        &["factMetrics.text"],
        NotMeeting("a connector card's facts"),
    ),
    (
        "ContextlessDialog.qml",
        &["fresh"],
        NotMeeting("the directory's people and your chats"),
    ),
    (
        "Conversation.qml",
        &["cloudAttach.context"],
        Reloaded(
            "the chat's last three messages as it shows them (masked), read again each time the attach menu opens",
        ),
    ),
    (
        "Conversation.qml",
        &["participants.visible"],
        NotMeeting("the participants pane's visibility"),
    ),
    (
        "Conversation.qml",
        &["windowMembers"],
        LetGo(
            "root.loadWindowChat()",
            "a chat window of its own asks for its members again, through the masking",
        ),
    ),
    (
        "Conversation.qml",
        &["quoting"],
        LetGo(
            "root.quoting = m ?",
            "a quote waiting in the compose box, as the message shows now",
        ),
    ),
    (
        "Conversation.qml",
        &["msgLoop.name", "embedLoop.name"],
        NotMeeting("a Loop component"),
    ),
    ("Conversation.qml", &["botConfig"], NotMeeting("a bot")),
    (
        "Conversation.qml",
        &["renameField.text", "renameDialog.failure"],
        NotMeeting("a tab"),
    ),
    (
        "Conversation.qml",
        &["addPeople.members", "member"],
        InPopup("the chat's members for Add people and the member being removed"),
    ),
    (
        "CoreAppWindow.qml",
        &["chatName", "tabConfig.placeName"],
        NotMeeting("an app's chat and place"),
    ),
    (
        "CreateChannelDialog.qml",
        &["teamName", "memberStep.pendingName", "dlg.name", "name"],
        NotMeeting("a new channel and its members"),
    ),
    ("CreateFiles.qml", &["lastMade"], NotMeeting("a file")),
    (
        "CreateTeamDialog.qml",
        &[
            "channelNames",
            "nameField.text",
            "lastName",
            "dlg.pickMembers",
            "dlg.channelNames",
        ],
        NotMeeting("a new team and its members"),
    ),
    (
        "CustomEmojiAdd.qml",
        &["sourceName"],
        NotMeeting("an emoji's file"),
    ),
    (
        "DiscoverView.qml",
        &["card.quote"],
        NotMeeting("a post's quote (Discover's posts, not a meeting chat)"),
    ),
    (
        "EditTeamDialog.qml",
        &["nameField.text"],
        NotMeeting("a team"),
    ),
    (
        "EventsView.qml",
        &[
            "uninstallDialog.title",
            "form.templateName",
            "allOptions.people",
            "collection",
            "collectionPeople",
            "collName.text",
            "collAdd.members",
            "person",
            "from",
            "presenters",
            "attendees",
            "form.presenters",
            "form.attendees",
            "edSender.text",
            "people",
        ],
        NotMeeting("the Teams events you organize (their people as you set them)"),
    ),
    (
        "FeedbackWindow.qml",
        &["contact"],
        NotMeeting("your own contact"),
    ),
    (
        "FileActions.qml",
        &[
            "pendingShortcut",
            "picker.peopleFound",
            "fileRequest.found",
            "ext",
            "nameInput.text",
            "suggNames",
            "people",
            "searchPeople",
            "shown",
            "trail",
            "pk.person",
            "pk.trail",
        ],
        NotMeeting("files and the directory"),
    ),
    (
        "FindPane.qml",
        &["pane.person"],
        NotMeeting("a filter you chose"),
    ),
    (
        "GroupPictureDialog.qml",
        &["chatName"],
        NotMeeting("a chat's name"),
    ),
    (
        "HoverCard.qml",
        &["pendingName", "who", "fallbackName"],
        InPopup("the hover card's person; Main.qml invalidates it on every masking change too"),
    ),
    (
        "ImageLightbox.qml",
        &["sender"],
        LetGoBy(
            "Main.qml",
            "imageLightbox.sender = m ?",
            "the picture viewer's sender, named again from the message as it shows now",
        ),
    ),
    (
        "JoinTeamPage.qml",
        &["codeError.text"],
        NotMeeting("a team"),
    ),
    (
        "KeptBoxes.qml",
        &["keptName"],
        NotMeeting("your own name, to see the sign-out (0.6.2, TASK-0978)"),
    ),
    (
        "LoopChromeBar.qml",
        &["title"],
        NotMeeting("a Loop component"),
    ),
    (
        "Main.qml",
        &["picked"],
        NotMeeting("the people you pick for a new chat"),
    ),
    (
        "Main.qml",
        &["window.popOutChatName", "chatBackend.currentChatName"],
        NotMeeting("a chat's name"),
    ),
    (
        "Main.qml",
        &[
            "btPairDialog.deviceName",
            "selectedFile",
            "window.tenantRoomOnJoin",
            "addedRoomName",
        ],
        NotMeeting("a device, a file or a room device"),
    ),
    (
        "Main.qml",
        &["imageLightbox.sender"],
        LetGo(
            "imageLightbox.sender = m ?",
            "the picture viewer's sender, named again from the message as it shows now",
        ),
    ),
    (
        "Main.qml",
        &[
            "window.manage",
            "tabConfig.placeName",
            "pendingUse",
            "conversation.tab",
        ],
        NotMeeting("a team, an app's place or a tab"),
    ),
    (
        "Main.qml",
        &["imageLightbox.from"],
        NotMeeting("a date formatter"),
    ),
    (
        "ManageAppsView.qml",
        &["title", "body"],
        NotMeeting("an app"),
    ),
    (
        "ManageChannel.qml",
        &["page.members"],
        NotMeeting("a channel's members"),
    ),
    (
        "MeetingForm.qml",
        &[
            "location",
            "hideAttendees",
            "required",
            "optional",
            "roomsKnown",
            "removedPlaces",
            "channel",
            "forwardDialog.people",
            "meetingOptions.people",
        ],
        NotMeeting("the meeting form you fill in (your invitees)"),
    ),
    (
        "MeetingRecapsView.qml",
        &["people"],
        InPopup("a recap's people list"),
    ),
    (
        "MeetingTabDialog.qml",
        &["names", "field.text", "failure"],
        NotMeeting("tab names"),
    ),
    (
        "MembersView.qml",
        &["view.members"],
        NotMeeting("a team's members"),
    ),
    (
        "MessageHost.qml",
        &["items"],
        InPopup("the Read by list's readers; MessageHost's masking handler closes it too"),
    ),
    (
        "MessageHost.qml",
        &["overflowUsers"],
        InPopupOf(
            "WhoReacted",
            "who reacted; MessageHost's masking handler closes it and lets go of its list too",
        ),
    ),
    (
        "ModeratorsDialog.qml",
        &["local", "dlg.results", "dlg.local"],
        NotMeeting("the moderators you pick from the directory"),
    ),
    (
        "NewChat.qml",
        &["picked"],
        NotMeeting("the people you pick for a new chat"),
    ),
    ("OdspCopilotPane.qml", &["fileName"], NotMeeting("a file")),
    (
        "OdspCopilotWeb.qml",
        &["web.pane.commandsSeen"],
        NotMeeting("a page's commands"),
    ),
    (
        "OneDriveShare.qml",
        &["fileName", "suggestions", "person", "ask", "picked"],
        NotMeeting("a file's sharing"),
    ),
    (
        "OneDriveView.qml",
        &["details.folder", "person", "selectedIds"],
        NotMeeting("a file's people"),
    ),
    (
        "OutlookFormPane.qml",
        &["pane.query"],
        NotMeeting("a search"),
    ),
    (
        "PaPane.qml",
        &["pickedNames"],
        NotMeeting("Power Automate's picks"),
    ),
    (
        "PeoplePane.qml",
        &["picker.numberAsked", "picker.results"],
        NotMeeting("the add-people picker's directory search"),
    ),
    (
        "PeoplePane.qml",
        &["who", "participantMenu.who"],
        InPopup("the participant menu's person"),
    ),
    (
        "PeopleTagPicker.qml",
        &["picked"],
        NotMeeting("the people you pick for a tag"),
    ),
    (
        "PeopleView.qml",
        &[
            "view",
            "catFlyout.contact",
            "deleteDialog.contact",
            "addDialog.results",
            "person",
            "fFirst.text",
            "contact",
            "fEmail.text",
        ],
        NotMeeting("your contacts"),
    ),
    (
        "PersonalCloudPicker.qml",
        &["path"],
        NotMeeting("a folder trail"),
    ),
    (
        "PersonalEventPage.qml",
        &["fPeople", "optionsDialog.people"],
        NotMeeting("your own event's people"),
    ),
    (
        "PersonalFilesTab.qml",
        &["conflictDialog.name"],
        NotMeeting("a file"),
    ),
    (
        "PersonalPeopleView.qml",
        &["blockDialog.person", "deleteDialog.person"],
        NotMeeting("your contacts"),
    ),
    (
        "PostBody.qml",
        &["postLoop.name", "fluidLoop.name"],
        NotMeeting("a Loop component"),
    ),
    (
        "PostThread.qml",
        &["cloudAttach.context"],
        Reloaded(
            "the chat's last three messages as it shows them (masked), read again each time the attach menu opens",
        ),
    ),
    (
        "PostThread.qml",
        &["compose.quote"],
        NotMeeting("a channel post's quote (a channel's posts, not a meeting chat)"),
    ),
    (
        "PreJoin.qml",
        &["prejoinPeople", "win.prejoinPeople"],
        Reloaded(
            "the pre-join screen's people, masked as published (scrub_prejoin) and sent again with each update",
        ),
    ),
    ("PreJoin.qml", &["room"], NotMeeting("a room device nearby")),
    (
        "ProfileCard.qml",
        &["who"],
        InPopup(
            "the profile card's person (a hidden person's profile is refused: request_profile)",
        ),
    ),
    (
        "RecapShareDialog.qml",
        &["picked", "suggestions"],
        NotMeeting("the people you share a recap with, from the directory"),
    ),
    (
        "RecapWindow.qml",
        &["lastName"],
        NotMeeting("your summary templates' names (the recap itself reloads: reloadForMasking)"),
    ),
    (
        "SearchView.qml",
        &[
            "person",
            "query",
            "personKeywords",
            "inPlace",
            "from",
            "personPop.picked",
            "personPop.from",
        ],
        NotMeeting("filters you chose"),
    ),
    ("SectionDialog.qml", &["from"], NotMeeting("a section")),
    (
        "SettingsView.qml",
        &[
            "window.appBarNames",
            "chanNotifyDialog.teamName",
            "buildingField.text",
            "query",
            "cgPage.full",
        ],
        NotMeeting("settings"),
    ),
    (
        "ShareChannelDialog.qml",
        &["dlg.results"],
        NotMeeting("the directory's people you share a channel with"),
    ),
    (
        "ShareFileDialog.qml",
        &["fileName", "noAccess"],
        NotMeeting("a file"),
    ),
    (
        "StoreView.qml",
        &["yourApps", "teamsCart"],
        NotMeeting("apps"),
    ),
    (
        "TabConfigDialog.qml",
        &["nameField.text", "app", "failure"],
        NotMeeting("a tab"),
    ),
    (
        "TabWindow.qml",
        &["item.teamName", "item.myName"],
        NotMeeting("your own name and a team"),
    ),
    (
        "TagDialog.qml",
        &[
            "nameField.text",
            "picked",
            "existing",
            "dlg.picked",
            "dlg.results",
        ],
        NotMeeting("a tag's members"),
    ),
    (
        "TagsView.qml",
        &["view.people"],
        NotMeeting("a tag's members"),
    ),
    ("TeamActionDialog.qml", &["teamName"], NotMeeting("a team")),
    (
        "TeamSettingsView.qml",
        &["open"],
        NotMeeting("a team's settings sections"),
    ),
    (
        "TitleBar.qml",
        &[
            "slashCmd",
            "slashPerson",
            "topPeople",
            "field.text",
            "notePicker.current",
        ],
        NotMeeting("go-to and search people (the directory)"),
    ),
    (
        "TransferDialog.qml",
        &["chosen"],
        NotMeeting("the person you transfer a call to"),
    ),
    (
        "VideoClipRecorder.qml",
        &["from"],
        NotMeeting("a clip's source"),
    ),
    (
        "VideoTileMenu.qml",
        &["who"],
        InPopup("a video tile's person"),
    ),
    (
        "WebAuthDialog.qml",
        &["stateName"],
        NotMeeting("a sign-in state"),
    ),
    (
        "WhoReacted.qml",
        &["fetched", "metrics.text"],
        InPopup("who reacted, and the width of their names"),
    ),
    (
        "WorkflowsDialog.qml",
        &["chatName", "channelName", "teamName"],
        NotMeeting("a team, channel or chat"),
    ),
];

/// QML copies of people the scanner can't know by their name or value (a
/// backend answer kept whole: `smartReplies = JSON.parse(json)`): #425's
/// manual sweep found them, and each must still be assigned where it says
/// (every_qml_copy_of_names_is_classified; TASK-0898).
const QML_OPAQUE_COPIES: [(&str, &[&str], QmlCopy); 9] = [
    (
        "CallWindow.qml",
        &["controlAlert"],
        LetGo(
            "win.controlAlert = null",
            "a give or take control alert naming someone now hidden goes",
        ),
    ),
    (
        "CallWindow.qml",
        &["dropPeer"],
        NotMeeting("a 1:1 call's other person"),
    ),
    (
        "CallWindow.qml",
        &["reactions"],
        Reloaded("reactions by the reacting person's id (no names), sent again with each update"),
    ),
    (
        "Conversation.qml",
        &["smartReplies"],
        LetGo(
            "root.smartReplies = null",
            "suggested replies, masked as published, go (the next message asks again)",
        ),
    ),
    (
        "Conversation.qml",
        &["recapWindows"],
        LetGo(
            "w.reloadForMasking()",
            "every open recap loads again through the masking",
        ),
    ),
    (
        "MeetingRecapsView.qml",
        &["podcasts"],
        LetGo(
            "root.loadPodcasts()",
            "an audio recap's list, scrubbed as published (scrub_with_every_mask) and read again",
        ),
    ),
    (
        "MeetingRecapsView.qml",
        &["transcriptCues"],
        LetGo(
            "root.transcriptCues = []",
            "an audio recap's captions, read again",
        ),
    ),
    (
        "Main.qml",
        &["activityPost", "activityMeeting"],
        NotMeeting("a channel post and a calendar event Activity opens, not a meeting chat's view"),
    ),
    (
        "MessageHost.qml",
        &["whoPending"],
        LetGo(
            "whoPending = null",
            "a who-reacted list about to open from a hover doesn't",
        ),
    ),
];

/// The type a QML file's root object is (its first line at column 0 that
/// opens an object: "Popup {").
fn qml_root(src: &str) -> &str {
    src.lines()
        .find_map(|l| {
            let name = l
                .strip_suffix('{')
                .or_else(|| l.split_once(" {").map(|(n, _)| n))?;
            let name = name.trim_end();
            (l.starts_with(|c: char| c.is_ascii_uppercase())
                && l[name.len()..].starts_with(" {")
                && name.chars().all(|c| c.is_ascii_alphabetic() || c == '.'))
            .then_some(name)
        })
        .unwrap_or_default()
}

/// Whether `s` holds `name {` with no identifier character (or a dot, with
/// `dot`) right before it.
fn has_object(s: &str, name: &str, dot: bool) -> bool {
    let pat = format!("{name} {{");
    s.match_indices(&pat).any(|(i, _)| {
        s[..i]
            .chars()
            .next_back()
            .is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_' || (dot && c == '.')))
    })
}

/// Every popup (a file whose root is a Popup, Dialog or Menu, or one
/// declared in another file) that holds typed input (a TextField,
/// TextArea, TextEdit or TextInput, or a component built on one) says
/// whether it closes when a meeting's masking tightens (`keepOnMasking`,
/// with why): the one path closes every open popup but those that keep,
/// and none that holds something typed is closed by default unseen
/// (TASK-0642).
#[test]
fn every_popup_with_typed_input_says_whether_it_keeps_on_masking() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("qml");
    let mut files: Vec<(String, String)> = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let file = path.file_name().unwrap().to_string_lossy().to_string();
        if let Some(name) = file.strip_suffix(".qml") {
            files.push((name.to_string(), std::fs::read_to_string(&path).unwrap()));
        }
    }
    let popup = |s: &str| matches!(qml_root(s), "Popup" | "Dialog" | "Menu");
    let builtin = |s: &str| {
        ["TextField", "TextArea", "TextEdit", "TextInput"]
            .iter()
            .any(|t| has_object(s, t, false))
    };
    let widgets: Vec<String> = files
        .iter()
        .filter(|(_, s)| {
            !popup(s)
                && !matches!(qml_root(s), "Window" | "QtObject" | "ApplicationWindow")
                && builtin(s)
        })
        .map(|(n, _)| n.clone())
        .collect();
    let typed = |b: &str| builtin(b) || widgets.iter().any(|w| has_object(b, w, true));
    let mut missing = Vec::new();
    let mut seen = 0;
    for (name, s) in &files {
        if name.starts_with("Harness") {
            continue;
        }
        if popup(s) {
            if typed(s) {
                seen += 1;
                if !s.contains("keepOnMasking") {
                    missing.push(format!("{name}.qml"));
                }
            }
            continue;
        }
        for kind in ["Popup", "Dialog", "Menu"] {
            let pat = format!("{kind} {{");
            for (at, _) in s.match_indices(&pat) {
                if s[..at]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
                {
                    continue;
                }
                let mut depth = 1;
                let mut end = at + pat.len();
                for (i, c) in s[end..].char_indices() {
                    match c {
                        '{' => depth += 1,
                        '}' => depth -= 1,
                        _ => {}
                    }
                    if depth == 0 {
                        end += i + 1;
                        break;
                    }
                }
                let block = &s[at..end.min(s.len())];
                if typed(block) {
                    seen += 1;
                    if !block.contains("keepOnMasking") {
                        let line = s[..at].matches('\n').count() + 1;
                        missing.push(format!("{name}.qml:{line}"));
                    }
                }
            }
        }
    }
    assert!(
        seen > 50,
        "only {seen} popups with typed input found: the scan is broken"
    );
    assert!(
        missing.is_empty(),
        "popups with typed input that don't say keepOnMasking: {missing:?}"
    );
}

/// An imBack (a hero, thumbnail or list card's button, a bot's suggested
/// imBack) goes as you as the bot gave it: the view's copy is masked, and
/// the backend maps it back to the stored one (item_as_sent), as a
/// messageBack's is (Codex).
#[test]
fn an_im_back_goes_as_the_bot_gave_it() {
    use crate::backend::chat::{card_pairs, card_restored};
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    set(mask(true, "attendee"));
    let raw = json!([{ "id": "1", "sender_mri": "28:bot",
        "cards": [{ "content": { "title": "Tasks", "buttons": [
            { "type": "imBack", "title": "Assign Ann Lee", "value": "assign Ann Lee" } ] } }],
        "suggested": [{ "title": "Ping Ann Lee", "kind": "imBack", "text": "ping Ann Lee" }] }]);
    let masked: Value = serde_json::from_str(&scrub_chat_json(THREAD, &raw.to_string())).unwrap();
    let pairs = card_pairs(&raw[0], &masked[0]);
    let button = masked[0]["cards"][0]["content"]["buttons"][0].clone();
    assert!(!button.to_string().contains("Ann Lee"), "{button}");
    let (sent, _) = card_restored(&pairs, button, json!({}));
    assert_eq!(sent["value"], "assign Ann Lee");
    let suggested = masked[0]["suggested"][0].clone();
    assert!(!suggested.to_string().contains("Ann Lee"), "{suggested}");
    let (sent, _) = card_restored(&pairs, suggested, json!({}));
    assert_eq!(sent["text"], "ping Ann Lee");
    // Every imBack goes through it: a chat's cards, a post's, and a bot's
    // suggested imBack.
    let conversation = include_str!("../qml/Conversation.qml");
    assert_eq!(
        conversation
            .matches(
                "onImBack: b => botCards.imBackButton(b, msg.modelData, cardLoader.index, \"\")"
            )
            .count(),
        2
    );
    let actions = include_str!("../qml/BotCardActions.qml");
    assert!(actions.contains("root.chatApi.itemAsSent(JSON.stringify(root.cardTarget(m, postId)), root.cardInvokeTag + key,"));
    let post = include_str!("../qml/PostBody.qml");
    assert_eq!(
        post.matches("onImBack: b => root.actions.imBackButton(b, root.message,")
            .count(),
        2
    );
    for card in [
        include_str!("../qml/HeroCard.qml"),
        include_str!("../qml/ListCard.qml"),
    ] {
        assert!(card.contains("else if (t === \"imback\") card.imBack(b)"));
    }
    let main = include_str!("../qml/Main.qml");
    assert_eq!(main.matches("Backends.chat.itemAsSent(").count(), 2);
    assert!(!main.contains("esc(action.text)"));
    // The card version a request is about is the same for every request on
    // the card, whichever view's form its op takes.
    use crate::backend::chat::card_shown_key;
    assert_eq!(card_shown_key("conv-invoke-12:1:0"), "conv-invoke-12:1:0");
    assert_eq!(
        card_shown_key("card-invoke-34:7|refresh:1:0"),
        "card-invoke-34:1:0"
    );
    assert_eq!(card_shown_key("card-invoke-34:8|1:0"), "card-invoke-34:1:0");
    forget();
}

/// A reduced recorder's participant-list lookup that fails (a timeout, a
/// 503) is forgotten as asked and tried again a few times while its call
/// is still the one shown, not left asked about with no answer (Codex).
#[test]
fn a_failed_recorder_lookup_is_tried_again() {
    use crate::backend::{COMPLIANCE_ASKED, compliance_retry_delay, forget_compliance_asked};
    assert!(compliance_retry_delay(0).is_some());
    assert!(compliance_retry_delay(2).is_some());
    assert!(compliance_retry_delay(3).is_none(), "bounded");
    *COMPLIANCE_ASKED.lock().unwrap() = ("call-a".into(), vec!["28:bot1".into(), "28:bot2".into()]);
    forget_compliance_asked("call-b", &["28:bot1".to_string()]);
    assert_eq!(
        COMPLIANCE_ASKED.lock().unwrap().1.len(),
        2,
        "another call's"
    );
    forget_compliance_asked("call-a", &["28:bot1".to_string()]);
    assert_eq!(
        COMPLIANCE_ASKED.lock().unwrap().1,
        vec!["28:bot2".to_string()]
    );
    *COMPLIANCE_ASKED.lock().unwrap() = (String::new(), Vec::new());
    let src = include_str!("backend.rs");
    let at = src.find("async fn fetch_compliance_of(").unwrap();
    let body = &src[at..];
    let body = &body[..body.find("\n}\n").unwrap()];
    assert_eq!(
        body.matches("retry_compliance_of(").count(),
        3,
        "both failures retry, and a reply that leaves a bot unresolved"
    );
    assert!(body.contains("let missing = unresolved_compliance_bots(&bots, &found,"));
    // A bot the answer resolves isn't asked again; one it leaves out is,
    // unless it left meanwhile.
    use crate::backend::unresolved_compliance_bots;
    let bots = vec!["28:a".to_string(), "28:b".to_string(), "28:c".to_string()];
    let found = vec![teams_cli::calling::compliance::ComplianceRecording {
        bot: "28:a".into(),
        ..Default::default()
    }];
    assert_eq!(
        unresolved_compliance_bots(&bots, &found, |b| b == "28:c"),
        vec!["28:b".to_string()]
    );
    let at = src.find("fn retry_compliance_of(").unwrap();
    let retry = &src[at..at + 1400];
    assert!(retry.contains("forget_compliance_asked(&call, &bots);"));
    assert!(retry.contains("compliance_call_key(&slot).as_deref() == Some(call.as_str())"));
}

/// Two cards on one message whose inputs show alike ("Attendee" for two
/// hidden defaults): an action on one maps back to its own card's values,
/// not the first match in the message (Codex).
#[test]
fn a_cards_inputs_map_back_to_that_card_alone() {
    use crate::backend::chat::{card_pairs, card_restored, shown_card_index};
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    let mut r = roster("attendee");
    r[2]["identity_masked"] = json!(true);
    r[2]["unmasked_name"] = json!("");
    set(mask_of(true, &r, ME, THREAD, "Attendee", "Attendee (%1)"));
    let card = |who: &str| {
        json!({ "content": { "type": "AdaptiveCard", "body": [
        { "type": "Input.Text", "id": "assignee", "value": who } ],
        "actions": [{ "type": "Action.Submit", "title": "Assign" }] } })
    };
    let raw =
        json!([{ "id": "1", "sender_mri": "28:bot", "cards": [card("Ann Lee"), card("Bob Ray")] }]);
    let masked: Value = serde_json::from_str(&scrub_chat_json(THREAD, &raw.to_string())).unwrap();
    assert_eq!(
        masked[0]["cards"][1]["content"]["body"][0]["value"],
        "Attendee"
    );
    let key = "card-invoke-9:1:1";
    let i = shown_card_index(key).unwrap();
    assert_eq!(i, 1);
    let pairs = card_pairs(&raw[0]["cards"][i], &masked[0]["cards"][i]);
    let action = masked[0]["cards"][1]["content"]["actions"][0].clone();
    let (_, inputs) = card_restored(&pairs, action, json!({ "assignee": "Attendee" }));
    assert_eq!(inputs["assignee"], "Bob Ray");
    let src = include_str!("backend_chat.rs");
    assert!(src.contains(".and_then(shown_card_index)"));
    forget();
}

/// The version of a card kept to map its actions back is the one the view
/// keeps: an older request's answer arriving after a newer one's doesn't
/// replace it, nor does an answer to a request made before the masking
/// changed (BotCardActions drops both; Codex).
#[test]
fn the_card_kept_for_mapping_back_is_the_one_the_view_keeps() {
    use crate::backend::chat::{card_request_seq, newer_card_request};
    assert_eq!(card_request_seq("card-invoke-34:7|refresh:1:0"), Some(7));
    assert_eq!(card_request_seq("card-invoke-34:12|1:0"), Some(12));
    assert_eq!(card_request_seq("conv-invoke-12:1:0"), None);
    assert!(newer_card_request(Some(8), Some(7)));
    assert!(
        !newer_card_request(Some(6), Some(7)),
        "an older answer after a newer one"
    );
    assert!(newer_card_request(Some(1), None));
    assert!(newer_card_request(None, Some(3)));
    let src = include_str!("backend_chat.rs");
    let at = src.find("pub fn card_invoke(").unwrap();
    let invoke = &src[at..at + 12000];
    assert!(invoke.contains("let generation = *self.masking_generation();"));
    assert!(invoke.contains("&& *this.masking_generation() == generation"));
    assert!(invoke.contains("&& newer_card_request(request_seq, kept_seq)"));
    let actions = include_str!("../qml/BotCardActions.qml");
    assert!(actions.contains("if (req && (root.installedSeqs[key] || 0) > req.seq) return"));
}

/// Sweep (TASK-0642), red-drilled: a private chat still being made with
/// someone the meeting now hides doesn't open, and an open one closes.
#[test]
fn sweep_a_private_chat_with_someone_now_hidden_closes_or_never_opens() {
    let window = include_str!("../qml/CallWindow.qml");
    let at = window
        .find("function onMaskingGenerationChanged() {")
        .unwrap();
    let handler = &window[at..at + 1400];
    assert!(
        handler.contains(
            "const hidden = id => win.people.some(p => p.id === id && p.identity_hidden)"
        )
    );
    assert!(
        handler.contains("if (t.members.some(m => hidden(m.id))) win.closePrivateTab(t.threadId)")
    );
    assert!(handler.contains(
        "if (win.pendingPrivateChat && win.pendingPrivateChat.people.some(m => hidden(m.id))) win.pendingPrivateChat = null"
    ));
    // (The one that opens it reads it: dropped, it opens nothing.)
    assert!(window.contains("const p = win.pendingPrivateChat"));
    assert!(window.contains("if (!p || p.oids !== oids"));
}

/// Sweep (TASK-0642), red-drilled: a give/take control alert naming someone
/// the meeting now hides goes.
#[test]
fn sweep_a_control_alert_naming_someone_now_hidden_goes() {
    let window = include_str!("../qml/CallWindow.qml");
    let at = window
        .find("function onMaskingGenerationChanged() {")
        .unwrap();
    assert!(window[at..at + 1600].contains(
        "if (win.controlAlert && win.controlAlert.mri && hidden(win.controlAlert.mri)) win.controlAlert = null"
    ));
}

/// Sweep (TASK-0642), red-drilled: suggested replies are masked by their
/// chat's meeting as they are published (a suggestion can name someone it
/// hides), classed as a signal naming people, and dropped on a masking
/// change.
#[test]
fn sweep_suggested_replies_are_masked_and_dropped_on_a_masking_change() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    set(mask(true, "attendee"));
    let set = json!({ "text": [{ "value": "Thanks, Ann Lee!" }] }).to_string();
    let shown = scrub_chat_json(THREAD, &set);
    assert!(
        !shown.contains("Ann Lee") && shown.contains("Thanks, Attendee!"),
        "{shown}"
    );
    forget();
    let chat = include_str!("backend_chat.rs");
    let at = chat.find("pub fn load_smart_replies(").unwrap();
    assert!(
        chat[at..at + 1800].contains("let json = identity_mask::scrub_chat_json(&chat, &json);")
    );
    // A pushed set too (TASK-0879).
    let at = chat
        .find("pub(super) fn on_pushed_suggested_replies(")
        .unwrap();
    assert!(
        chat[at..at + 1400].contains("let json = identity_mask::scrub_chat_json(&chat_id, &json);")
    );
    assert!(PEOPLE_SIGNALS.contains(&"smart_replies_ready"));
    let conversation = include_str!("../qml/Conversation.qml");
    let at = conversation
        .find("function onMaskingGenerationChanged() {")
        .unwrap();
    assert!(conversation[at..at + 300].contains("root.smartReplies = null"));
}

/// Sweep (TASK-0642), red-drilled: an audio recap's list and its captions
/// (no meeting to go by) lose the hidden names this session's masks know,
/// and are read again on a masking change.
#[test]
fn sweep_audio_recaps_are_scrubbed_and_read_again() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    set(mask(true, "attendee"));
    let captions = json!({ "text": "WEBVTT\n\n00:00.000 --> 00:02.000\nAnn Lee shared the plan." });
    let out = scrub_with_every_mask(&captions.to_string());
    assert!(
        !out.contains("Ann Lee") && out.contains("Attendee"),
        "{out}"
    );
    forget();
    assert_eq!(
        scrub_with_every_mask(&captions.to_string()),
        captions.to_string()
    );
    let qobject = include_str!("backend_qobject.rs");
    assert!(qobject.contains("matches!(kind.as_str(), \"podcasts\" | \"podcastCaptions\")"));
    assert!(qobject.contains("identity_mask::scrub_with_every_mask(&answer)"));
    let recaps = include_str!("../qml/MeetingRecapsView.qml");
    let at = recaps.find("function reloadForMasking() {").unwrap();
    let reload = &recaps[at..at + 600];
    assert!(reload.contains("if (root.podcasts) root.loadPodcasts()"));
    assert!(reload.contains("root.transcriptCues = []"));
    assert!(reload.contains("if (root.detailTab === \"transcript\") root.loadTranscript()"));
}

/// A hidden name stored reversed and drawn in order by a bidi override (or
/// any explicit bidi control or mark, or its character reference) doesn't
/// show: the controls go, so the text is drawn as stored, the order names
/// are looked for in, and a name stored in order is masked (Codex security
/// review).
#[test]
fn bidi_controls_cant_draw_a_hidden_name_out_of_order() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    set(mask(true, "attendee"));
    for written in [
        "Hi \u{202e}eeL nnA\u{202c}",
        "<p>Hi \u{202e}eeL nnA\u{202c}</p>",
        "<p>Hi &#8238;eeL nnA&#8236;</p>",
        "<p>Hi &#x202E;eeL nnA&#x202C;</p>",
        "Hi \u{200f}Lee\u{200f} \u{2067}Ann\u{2069}",
    ] {
        let mut v = json!([{ "sender_mri": PRESENTER, "text": written }]);
        current().scrub(&mut v, false);
        let text = v[0]["text"].as_str().unwrap();
        assert!(!text.chars().any(bidi_control), "{written:?}: {text:?}");
        assert!(
            !text.contains("&#8238;") && !text.to_ascii_lowercase().contains("&#x202e;"),
            "{text:?}"
        );
    }
    // In order, it is masked as ever.
    let mut v = json!([{ "sender_mri": PRESENTER, "text": "Hi \u{202d}Ann Lee\u{202c}" }]);
    current().scrub(&mut v, false);
    assert_eq!(v[0]["text"], "Hi Attendee");
    forget();
}

/// Names and text are compared in their compatibility decomposition, case
/// folded: a fullwidth name, a ligature in one, a sharp s written "ss", in
/// any case, is the name (the coordinator's NFKC check). (Confusables from
/// other scripts, a Cyrillic "А", are not: name-in-text matching is
/// best-effort against crafted text; TASK-0642's follow-up.)
#[test]
fn compatibility_forms_and_case_folding_dont_hide_a_name() {
    assert_eq!(fold("Ａｎｎ Ｌｅｅ"), fold("ann lee"));
    assert_eq!(fold("ﬁona"), fold("FIONA"));
    assert_eq!(fold("Straße"), fold("STRASSE"));
    let names = vec!["Ann Lee".to_string()];
    let out = across_html("<p>Hi Ａｎｎ Ｌｅｅ!</p>", &names, &[], "Attendee", true);
    assert_eq!(out, "<p>Hi Attendee!</p>");
    let names = vec!["Fiona Groß".to_string()];
    let out = across_html("<p>Hi ﬁona GROSS!</p>", &names, &[], "Attendee", true);
    assert_eq!(out, "<p>Hi Attendee!</p>");
    // Through the masking: plain text too.
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    set(mask(true, "attendee"));
    let mut v = json!([{ "sender_mri": PRESENTER, "text": "Thanks Ａｎｎ Ｌｅｅ" }]);
    current().scrub(&mut v, false);
    assert_eq!(v[0]["text"], "Thanks Attendee");
    forget();
}

/// Text drawn unseen by its style inside a hidden name (a colour with no
/// alpha, as Qt reads "#AARRGGBB"; the same as its background, its own or
/// an ancestor's; or the same as the surface the view draws it on, a
/// bubble in some theme) can't make the text shown read as the name: in a
/// masked meeting a message's text colours and backgrounds go, so it is
/// drawn in the view's own colours and matched as drawn (Codex security
/// review; TASK-0904).
#[test]
fn text_styled_unseen_inside_a_name_is_drawn() {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    forget();
    // Outside a masked meeting a message keeps its colours.
    let coloured = "<p>Hi Ann<span style=\"color:#f5f5f5\">X</span> Lee</p>";
    let mut v = json!([{ "sender_mri": PRESENTER, "html": coloured }]);
    current().scrub(&mut v, false);
    assert_eq!(v[0]["html"], coloured);
    set(mask(true, "attendee"));
    // The X is drawn now: the text shows "AnnX Lee" as it is stored, not
    // the name.
    for (html, shown) in [
        (coloured, "<p>Hi Ann<span>X</span> Lee</p>"),
        (
            "<p>Hi Ann<span style=\"color:#00000000\">X</span> Lee</p>",
            "<p>Hi Ann<span>X</span> Lee</p>",
        ),
        (
            "<p>Hi Ann<span style=\"color:#fff;background-color:#ffffff\">X</span> Lee</p>",
            "<p>Hi Ann<span>X</span> Lee</p>",
        ),
        (
            "<p>Hi Ann<span style=\"color:rgb(1, 2, 3);background-color:#010203\">X<b>Y</b></span> Lee</p>",
            "<p>Hi Ann<span>X<b>Y</b></span> Lee</p>",
        ),
        (
            "<p>Hi <span style=\"color:#fff;background-color:#000\">Ann<span style=\"color:#000\">X</span> Lee</span></p>",
            "<p>Hi <span>Ann<span>X</span> Lee</span></p>",
        ),
    ] {
        let mut v = json!([{ "sender_mri": PRESENTER, "html": html }]);
        current().scrub(&mut v, false);
        assert_eq!(v[0]["html"], shown, "{html}");
    }
    // Other declarations stay; a name split by coloured spans is still
    // found.
    let mut v = json!([{ "sender_mri": PRESENTER,
        "html": "<p>Hi <span style=\"color:#292929\">Ann</span> <span style=\"font-size:14px; Background-Color:#000; color:#fff\">Lee</span>!</p>" }]);
    current().scrub(&mut v, false);
    let html = v[0]["html"].as_str().unwrap();
    assert!(!html.to_ascii_lowercase().contains("color"), "{html}");
    assert!(html.contains("<span style=\"font-size:14px\">"), "{html}");
    assert!(
        html.contains("Attendee") && !html.contains("Ann") && !html.contains("Lee"),
        "{html}"
    );
    // A coloured mention or link still looks like one: their look is the
    // message stylesheet's (.mention, .mention-me, a: by role, not an
    // inline colour), and a hidden person's mention stays a mention.
    let mut v = json!([{ "sender_mri": PRESENTER,
        "html": "<p><span style=\"color:#b6424c\"><span class=\"mention\">Pat Presenter</span></span> see <a href=\"https://contoso.com/x\"><span style=\"color:#b6424c\">this</span></a> <span class=\"mention\">Ann Lee</span></p>" }]);
    current().scrub(&mut v, false);
    assert_eq!(
        v[0]["html"],
        "<p><span><span class=\"mention\">Pat Presenter</span></span> see <a href=\"https://contoso.com/x\"><span>this</span></a> <span class=\"mention\">Attendee</span></p>"
    );
    // (MessageText reads the window's theme through its root's typed
    // alias, `root.th`: TASK-0666.)
    let text = include_str!("../qml/MessageText.qml");
    assert!(text.contains("<style>a { color: \" + root.th.link"));
    assert!(text.contains(".mention { color: \" + root.th.brandForeground1"));
    assert!(text.contains(".mention-me { color: \" + root.th.mentionMe"));
    forget();
    // Only tags' attributes change: text that reads like one stays.
    let text = "<p><code>style=\"color:red\"</code></p>";
    assert_eq!(without_colors(text), None);
    assert_eq!(without_colors("<p>plain</p>"), None);
    assert_eq!(
        without_colors(
            "<p style=\"line-height:20px\"><span style=\"background-color:#fdd472\">hi</span></p>"
        )
        .as_deref(),
        Some("<p style=\"line-height:20px\"><span>hi</span></p>")
    );
}

/// A demotion while the main meeting is held for a breakout room is kept
/// with it, and the role a resumed meeting's list gives is never
/// overwritten by the one kept from before the hold (TASK-0904, Codex).
#[test]
fn a_held_main_meetings_role_change_is_kept_and_never_overwritten() {
    use crate::backend::{held_main_roster_self, resumed_role};
    let me = "8:orgid:00000000-0000-0000-0000-0000000000ee";
    // People as a roster update gives them.
    let people = |list: &[(&str, &str)]| {
        let mut participants = serde_json::Map::new();
        for (id, role) in list {
            participants.insert(
                id.to_string(),
                json!({ "details": { "displayName": "Someone" }, "meetingRole": role }),
            );
        }
        let event = json!({ "callAgentPath": "conversation/rosterUpdate/",
            "body": { "participants": participants } });
        teams_cli::calling::roster::roster_delta(&event.to_string()).unwrap_or_default()
    };
    let p = |id: &str, role: &str| people(&[(id, role)]).remove(0);
    let delta = people(&[(me, "attendee"), (ANN, "presenter")]);
    let mine = held_main_roster_self(delta, &me.to_uppercase());
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0].role, "attendee");
    assert_eq!(
        resumed_role(&[p(me, "attendee")], me),
        Some("attendee".to_string())
    );
    assert_eq!(resumed_role(&[p(me, "")], me), None);
    assert_eq!(resumed_role(&[p(ANN, "presenter")], me), None);
    let src = include_str!("backend.rs");
    assert!(src.contains(
        "let mine = held_main_roster_self(delta, &crate::backend::user_mri_any_thread());"
    ));
    assert!(
        src.contains(
            "if listed_role.is_none() {\n                this.as_mut().apply_roster(mine);"
        )
    );
    // Its capability updates are kept with it too (TASK-0897): the way back
    // builds its view from the held call's capability.
    let held = &src[src.find("// The held main meeting's events").unwrap()..];
    let held = &held[..held
        .find("// A live meeting the Live meetings dialog watches.")
        .unwrap()];
    assert!(held.contains("if c.apply_capability(event) {"));
    assert!(include_str!("backend_calling.rs").contains("let view = JoinedView::of(&main);"));
}
