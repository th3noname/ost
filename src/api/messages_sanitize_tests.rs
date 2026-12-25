// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The message sanitiser against broken and hostile HTML: a message is
//! whatever its sender (or anyone who can post into the chat through the
//! API) sent, so cut-off tags, unclosed elements and scripts must leave
//! safe, balanced rich text and never run or show markup. And Teams'
//! control messages with parts missing, which must word a row only where
//! Teams does.

use super::*;

const MENTION: &str = r#"<span itemtype="http://schema.skype.com/Mention" itemid="0">"#;

/// A tag cut off at the end of a message shows as text, never as a tag.
#[test]
fn a_tag_cut_off_at_the_end_shows_as_text() {
    assert_eq!(sanitize_html("a <b"), "a &lt;b");
    assert_eq!(
        sanitize_html(r#"<p>hi</p><img src="x" onerror="alert(1)""#),
        "<p>hi</p>&lt;img src=&quot;x&quot; onerror=&quot;alert(1)&quot;"
    );
}

/// A script or style element goes with its content, whatever its case,
/// and one never closed takes the rest of the message with it (nothing of
/// it shows as text).
#[test]
fn scripts_and_styles_go_with_their_content_closed_or_not() {
    assert_eq!(
        sanitize_html("<SCRIPT type=x>steal()</ScRiPt >after"),
        "after"
    );
    assert_eq!(sanitize_html("<p>keep</p><script>steal()"), "<p>keep</p>");
    assert_eq!(sanitize_html("<style>p{display:none}<p>also styled"), "");
    // (A closing tag alone, with nothing open, is just dropped.)
    assert_eq!(sanitize_html("x</script>y"), "xy");
}

/// A video clip's fallback text goes with it, also when its closing tag
/// never comes; a self-closed one leaves what follows.
#[test]
fn a_video_clips_fallback_text_goes_closed_or_not() {
    assert_eq!(
        sanitize_html("before<video src=x>Video-Clip and the rest"),
        "before"
    );
    assert_eq!(sanitize_html("a<video src=x/>b"), "ab");
    assert_eq!(sanitize_html("a<video>Video-Clip</VIDEO>b"), "ab");
}

/// Elements a message leaves open are closed at its end (innermost
/// first), so one message's formatting, link or mention never runs into
/// the next one drawn after it.
#[test]
fn what_a_message_leaves_open_is_closed_at_its_end() {
    assert_eq!(
        sanitize_html(&format!("{MENTION}Ann")),
        r#"<span class="mention">Ann</span>"#
    );
    assert_eq!(
        sanitize_html(r#"<a href="https://x.test">go"#),
        r#"<a href="https://x.test">go</a>"#
    );
    assert_eq!(
        sanitize_html("<ul><li><b>one"),
        "<ul><li><b>one</b></li></ul>"
    );
}

/// A closing tag closes what was opened inside it too, a link among them:
/// the link ends where its list does.
#[test]
fn a_closing_tag_ends_the_link_inside_it() {
    assert_eq!(
        sanitize_html(r#"<ul><li><a href="https://x.test">y</ul>after"#),
        r#"<ul><li><a href="https://x.test">y</a></li></ul>after"#
    );
}

/// A code block nested past the limit Qt's rich text can draw safely is
/// dropped as a block (its text stays), with its closing tag.
#[test]
fn a_code_block_nested_too_deep_keeps_only_its_text() {
    let depth = crate::html_safe::MAX_DEPTH;
    let html = format!(
        "{}<pre>deep code</pre>{}",
        "<b>".repeat(depth),
        "</b>".repeat(depth)
    );
    let out = sanitize_html(&html);
    assert!(!out.contains("<pre") && !out.contains("</pre"), "{out}");
    assert!(out.contains("deep code"));
    assert_eq!(out.matches("<b>").count(), out.matches("</b>").count());
}

/// A code block's language is kept only when it is a plain language name:
/// anything else (quotes, markup, an empty or overlong name) leaves a plain
/// block.
#[test]
fn a_code_blocks_language_is_kept_only_when_it_is_a_name() {
    assert_eq!(
        sanitize_html(r#"<pre class="language-c++">x</pre>"#),
        r#"<pre class="language-c++">x</pre>"#
    );
    for class in [
        r#"language-a&quot; onload=&quot;x"#,
        "language-",
        &format!("language-{}", "a".repeat(41)),
        "highlight",
    ] {
        let out = sanitize_html(&format!(r#"<pre class="{class}">x</pre>"#));
        assert_eq!(out, "<pre>x</pre>", "{class}");
    }
}

/// Teams' formatting bar's colours and sizes are kept, made safe: colours
/// only as hex or rgb(), sizes as pixels between 8 and 48; anything else
/// in a style (a url(), an expression, a position) goes.
#[test]
fn a_spans_style_keeps_only_safe_colours_and_sizes() {
    assert_eq!(
        sanitize_html(
            r#"<span style="color: RGB(255, 0, 0); background-color:url(javascript:x); font-size: x-large; position:fixed">t</span>"#
        ),
        r#"<span style="color:rgb(255, 0, 0); font-size:24px">t</span>"#
    );
    assert_eq!(
        text_style("background-color:#FFF0F0;font-size:9999px").as_deref(),
        Some("background-color:#fff0f0; font-size:48px")
    );
    for size in [
        "xx-small", "x-small", "small", "medium", "large", "xx-large",
    ] {
        assert!(
            text_style(&format!("font-size:{size}")).is_some_and(|s| s.ends_with("px")),
            "{size}"
        );
    }
    assert_eq!(
        text_style("font-size:2px").as_deref(),
        Some("font-size:8px")
    );
    // Not numbers, not colours: nothing kept, so no style at all.
    for bad in [
        "font-size:NaNpx",
        "font-size:infpx",
        "color:rgb(1,2,3) url(x)",
        "color:#12",
        "color:red;behavior:url(x.htc)",
        "nonsense",
    ] {
        assert_eq!(text_style(bad), None, "{bad}");
    }
    assert_eq!(sanitize_html(r#"<span style="color:red">t</span>"#), "t");
}

/// Teams' control messages with parts missing or odd, as the chat service
/// can send them: a row only where Teams shows one, naming who it can.
#[test]
fn control_messages_with_parts_missing_show_only_what_teams_shows() {
    let add = |body: &str| {
        chat_event(
            "ThreadActivity/AddMember",
            &format!("<addmember>{body}</addmember>"),
        )
    };
    // Added with the past week's history (eventtime minus sharehistorytime,
    // in whole days, rounded).
    let e = add(
        "<eventtime>1797900000000</eventtime><initiator>8:orgid:a</initiator>\
         <target>8:orgid:b</target><sharehistorytime>1797295200000</sharehistorytime>",
    )
    .unwrap();
    assert_eq!((e.kind.as_str(), e.history_days), ("AddMember", Some(7)));
    assert_eq!(e.targets, ["8:orgid:b"]);
    // No history shared, or a time that isn't one: no days.
    for share in ["", "<sharehistorytime>soon</sharehistorytime>"] {
        let e = add(&format!(
            "<eventtime>1797900000000</eventtime><initiator>8:orgid:a</initiator>\
             <target>8:orgid:b</target>{share}"
        ))
        .unwrap();
        assert_eq!(e.history_days, None, "{share}");
    }
    // Nobody who added: no row (Teams can't word one).
    assert_eq!(add("<target>8:orgid:b</target>"), None);
    // Removing nobody, or only a bot (its app's own row says so): none.
    assert_eq!(
        chat_event(
            "ThreadActivity/DeleteMember",
            "<deletemember><initiator>8:orgid:a</initiator></deletemember>"
        ),
        None
    );
    assert_eq!(
        chat_event(
            "ThreadActivity/DeleteMember",
            "<deletemember><initiator>8:orgid:a</initiator><target>28:bot</target></deletemember>"
        ),
        None
    );
    // Someone who joined with no target named: they joined.
    let joined = chat_event(
        "ThreadActivity/MemberJoined",
        "<memberjoined><initiator>8:orgid:c</initiator></memberjoined>",
    )
    .unwrap();
    assert_eq!(joined.targets, ["8:orgid:c"]);
    assert_eq!(
        chat_event("ThreadActivity/MemberLeft", "<memberleft></memberleft>"),
        None
    );
    let picture = chat_event(
        "ThreadActivity/PictureUpdate",
        "<pictureupdate><initiator>8:orgid:a</initiator></pictureupdate>",
    )
    .unwrap();
    assert_eq!(
        (picture.kind.as_str(), picture.actor.as_str()),
        ("PictureUpdate", "8:orgid:a")
    );
    let renamed = chat_event(
        "ThreadActivity/MemberRenamed",
        "<memberrenamed><initiator>8:orgid:a</initiator><value>Ann L.</value></memberrenamed>",
    )
    .unwrap();
    assert_eq!(renamed.value, "Ann L.");
    // A meeting's members as JSON: one without a name is listed by id, a
    // member with none at all is skipped, and none left is no row.
    let json = chat_event(
        "ThreadActivity/MemberJoined",
        r#"{"initiator":"8:orgid:a","members":[{"id":"8:orgid:b","friendlyname":""},{"friendlyname":"No Id"}]}"#,
    )
    .unwrap();
    assert_eq!(json.targets, ["8:orgid:b"]);
    assert!(json.names.is_empty());
    assert_eq!(
        chat_event(
            "ThreadActivity/MemberJoined",
            r#"{"initiator":"8:orgid:a","members":[]}"#
        ),
        None
    );
    // Not a control message at all.
    assert_eq!(chat_event("RichText/Html", "<p>hi</p>"), None);
}
