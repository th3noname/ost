# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT

"""Tests for tools/lint/qml_text_strings.py (TASK-1106)."""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(__file__))
import qml_text_strings as q  # noqa: E402


def files(d):
    return lambda name: d.get(name, "")


# link_gate.rs's card test as it was when #929 renamed AdaptiveCard.qml's
# backend reads (7426ded66 fixed the test by the new spelling).
LINK_GATE = r'''
    #[test]
    fn card_markup_takes_hrefs_from_the_gate() {
        // Don't "simplify" this: the card's hrefs go through the gate.
        let card = include_str!("../qml/AdaptiveCard.qml");
        assert!(card.contains("backend.linkHref(String(url))"));
        let c = '"';
        assert!(card.contains(r#"onLinkActivated: url => open(url)"#), "{c}");
    }
'''
CARD_THEN = 'Text { onLinkActivated: url => open(url); href: backend.linkHref(String(url)) }'
CARD_NOW = 'Text { onLinkActivated: url => open(url); href: Backends.core.linkHref(String(url)) }'

# draft_keys.test.mjs's check of PostThread.qml as lint round 3c found it.
DRAFT_KEYS = r'''
const post = readFileSync(new URL("../qml/PostThread.qml", import.meta.url), "utf8");
// "a quote in a comment" doesn't pair with anything
assert.ok(post.indexOf("DraftKeys.takeKept(chatBackend, compose, openedKey)") > 0);
assert.match(post, /onThreadKeyChanged:\s*"\{ resetCompose\(\)/);
const t = `onCancelled: ${name}.emptyReply()`;
'''
POST_THEN = 'if (openedKey) DraftKeys.takeKept(chatBackend, compose, openedKey)\nonCancelled: win.emptyReply()'
POST_NOW = 'if (openedKey) DraftKeys.takeKept(Backends.chat, compose, openedKey)\nonCancelled: win.emptyReply()'


class Lexers(unittest.TestCase):
    def test_rust(self):
        texts = [t for _, t in q.rust_literals(LINK_GATE)]
        self.assertIn("../qml/AdaptiveCard.qml", texts)
        self.assertIn("backend.linkHref(String(url))", texts)
        self.assertIn("onLinkActivated: url => open(url)", texts)  # a raw string
        self.assertIn("{c}", texts)
        # The comment's and the char literal's quotes pair with nothing.
        self.assertNotIn("simplify", " ".join(texts))

    def test_javascript(self):
        texts = [t for _, t in q.js_literals(DRAFT_KEYS)]
        self.assertIn("DraftKeys.takeKept(chatBackend, compose, openedKey)", texts)
        self.assertIn("onCancelled: ", texts)  # a template's literal parts
        self.assertIn(".emptyReply()", texts)
        # A regular expression literal and a comment hold no strings.
        self.assertNotIn("a quote in a comment", " ".join(texts))
        self.assertFalse(any("resetCompose" in t for t in texts))

    def test_offsets_give_the_line(self):
        off = next(o for o, t in q.rust_literals(LINK_GATE) if t == "backend.linkHref(String(url))")
        self.assertEqual(LINK_GATE[:off].count("\n") + 1, 6)


class Lost(unittest.TestCase):
    def test_the_929_assert_is_found(self):
        hits, notices = q.lost("desktop/src/link_gate.rs", LINK_GATE,
                               files({"AdaptiveCard.qml": CARD_NOW}), files({"AdaptiveCard.qml": CARD_THEN}))
        self.assertEqual(len(hits), 1)
        self.assertIn("link_gate.rs:6: 'backend.linkHref(String(url))' (gone from AdaptiveCard.qml)", hits[0])
        self.assertEqual(notices, [])

    def test_the_3c_node_test_is_found(self):
        hits, _ = q.lost("desktop/tests/draft_keys.test.mjs", DRAFT_KEYS,
                         files({"PostThread.qml": POST_NOW}), files({"PostThread.qml": POST_THEN}))
        self.assertEqual(len(hits), 1)
        self.assertIn("DraftKeys.takeKept(chatBackend, compose, openedKey)", hits[0])

    def test_an_absence_check_is_not_lost(self):
        # Codex on #943: a test that the old spelling is gone passes once the
        # rename removed it; it isn't a lost string.
        now, then = files({"AdaptiveCard.qml": CARD_NOW}), files({"AdaptiveCard.qml": CARD_THEN})
        rust = ('let card = include_str!("../qml/AdaptiveCard.qml");\n'
                'assert!(card.contains("Backends.core.linkHref(String(url))"));\n'
                'assert!(!card.contains("backend.linkHref(String(url))"));\n'
                'assert!(!card\n    .contains(r#"backend.linkHref(String(url))"#));\n'
                'assert!(card.find("backend.linkHref(String(url))").is_none());\n'
                'assert_eq!(card.contains("backend.linkHref(String(url))"), false);\n')
        self.assertEqual(q.lost("link_gate.rs", rust, now, then), ([], []))
        js = ('const card = readFileSync(new URL("../qml/AdaptiveCard.qml", import.meta.url), "utf8");\n'
              'assert.ok(!card.includes("backend.linkHref(String(url))"));\n'
              'assert.doesNotMatch(card, /backend\\.linkHref\\(String\\(url\\)\\)/);\n'
              'assert.ok(card.indexOf("backend.linkHref(String(url))") < 0);\n'
              'assert.equal(card.indexOf(\'backend.linkHref(String(url))\'), -1);\n')
        hits, notices = q.lost("x.test.mjs", js, now, then)
        self.assertEqual((hits, notices), ([], []))

    def test_a_check_with_another_bang_is_a_notice(self):
        now, then = files({"AdaptiveCard.qml": CARD_NOW}), files({"AdaptiveCard.qml": CARD_THEN})
        src = ('let card = include_str!("../qml/AdaptiveCard.qml");\n'
               'assert!(!ok || card.contains("backend.linkHref(String(url))"));\n')
        hits, notices = q.lost("y.rs", src, now, then)
        self.assertEqual(hits, [])
        self.assertEqual(len(notices), 1)
        self.assertIn("an absence check? look", notices[0])

    def test_the_new_spelling_is_clean(self):
        fixed = LINK_GATE.replace("backend.linkHref", "Backends.core.linkHref")
        self.assertEqual(q.lost("link_gate.rs", fixed, files({"AdaptiveCard.qml": CARD_NOW}),
                                files({"AdaptiveCard.qml": CARD_THEN})), ([], []))

    def test_still_in_another_named_file_is_a_notice(self):
        src = 'let a = include_str!("../qml/Main.qml"); let b = include_str!("../qml/CallWindow.qml");\n' \
              'const NEEDLES: &[&str] = &["chatBackend.currentChatName"];\n'
        main = "chatBackend.currentChatName = n"
        now = files({"Main.qml": main, "CallWindow.qml": "Backends.chat.currentChatName"})
        then = files({"Main.qml": main, "CallWindow.qml": "chatBackend.currentChatName"})
        hits, notices = q.lost("x.rs", src, now, then)
        self.assertEqual(hits, [])
        self.assertEqual(len(notices), 1)
        self.assertIn("still in Main.qml", notices[0])

    def test_a_file_naming_no_qml_is_skipped(self):
        src = 'assert!(s.contains("backend.linkHref(String(url))"));'
        self.assertEqual(q.lost("y.rs", src, files({}), files({})), ([], []))


if __name__ == "__main__":
    unittest.main()
