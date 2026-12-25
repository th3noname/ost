// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// Teams' search results page layout (TASK-0671). Measured on Teams desktop
// 26334 (testpc1, ost-test1), its page held at 984 x 780 CSS px over CDP,
// on 2026-12-21:
// - the column is 816 at most, centred in the page left of its 14 px
//   scrollbar gutter, with padding 30 left. The tab row keeps 60 right and
//   the results keep 8 right. At 984 (a 916 page right of the 68 app bar),
//   the tabs and results start at 141. On All, the sections are 778 wide;
//   the other tabs' cards are 760 (Files 2 further right, at 143);
// - All lists People, Messages, Group chats, Channels, Files and Meetings,
//   in that order, whatever order the service sends. People, Group chats
//   and Channels are carousels: People cards 246 x 80, 10 apart, up to 8;
//   group chat and channel cards 294 x 80, 8 apart, up to 3. Each has
//   Previous and Next at its heading's right end, and "More …" below;
// - the tabs are All, Messages, Files, People, Channels, Group chats and
//   Meetings, then "+2" for Images and Communities.

export const GUTTER = 14;
export const COLUMN = 816;
export const PAD_LEFT = 30;
export const PAD_RIGHT = 8;
export const TABS_PAD_RIGHT = 60;
export const LIST_WIDTH = 760;

// The column for a page `width` wide (the results' width, right of the app
// bar): x where the tabs and results start, the tab row's width, and the
// results' width on `tab`.
export function column(width, tab) {
    const col = Math.min(COLUMN, Math.max(0, width - GUTTER));
    const x = Math.max(0, (width - GUTTER - col) / 2) + PAD_LEFT;
    const inner = Math.max(0, col - PAD_LEFT - PAD_RIGHT);
    return {
        x: x + (tab === "files" ? 2 : 0),
        tabsWidth: Math.max(0, col - PAD_LEFT - TABS_PAD_RIGHT),
        width: tab === "all" ? inner : Math.min(LIST_WIDTH, inner),
    };
}

export const ALL_ORDER = ["people", "messages", "groupchats", "channels", "files", "meetings"];
// `inset`: the first card from the strip's left; the strip starts 2 left of
// the column, for the cards' shadow (Teams: People cards 1 in, the others 2).
export const CAROUSELS = {
    people: { card: 246, gap: 10, max: 8, inset: 3 },
    groupchats: { card: 294, gap: 8, max: 3, inset: 4 },
    channels: { card: 294, gap: 8, max: 3, inset: 4 },
};

export const MAIN_TABS = ["all", "messages", "files", "people", "channels", "groupchats", "meetings"];
export const MORE_TABS = ["images", "communities"];

// The tab pills shown with `tab` chosen: the main ones, or, for a tab from
// "+", the main ones but the last with that tab in its place.
export function shownTabs(tab) {
    return MORE_TABS.indexOf(tab) >= 0 ? MAIN_TABS.slice(0, MAIN_TABS.length - 1).concat([tab]) : MAIN_TABS.slice();
}
export function hiddenTabs(tab) {
    const shown = shownTabs(tab);
    return MAIN_TABS.concat(MORE_TABS).filter(t => shown.indexOf(t) < 0);
}

// A carousel `view` wide holding `n` cards: where Previous and Next move
// its scroll position `at` to, a page of whole cards at a time; null at
// either end. The first card sits `inset` in from the view's left.
export function carouselPage(view, n, spec, at) {
    const step = spec.card + spec.gap;
    const content = spec.inset + n * spec.card + Math.max(0, n - 1) * spec.gap + spec.inset;
    const last = Math.max(0, content - view);
    const page = Math.max(1, Math.floor((view - spec.inset) / step)) * step;
    return {
        overflows: last > 0.5,
        prev: at > 0.5 ? Math.max(0, at - page) : null,
        next: at < last - 0.5 ? Math.min(last, at + page) : null,
    };
}

// Where the strip scrolls to when the keyboard focus lands on card i (a
// card clipped by the strip would take the focus unseen): unchanged when
// the card is already whole in view; else the least scroll that shows it,
// a card left of the view at the start (as Previous's pages), one right of
// it at the end, never past either end.
export function carouselReveal(view, n, spec, at, i) {
    const step = spec.card + spec.gap;
    const content = spec.inset + n * spec.card + Math.max(0, n - 1) * spec.gap + spec.inset;
    const last = Math.max(0, content - view);
    const left = spec.inset + i * step;
    const right = left + spec.card;
    if (left - spec.inset < at - 0.5) return Math.max(0, left - spec.inset);
    if (right + spec.inset > at + view + 0.5) return Math.min(last, right + spec.inset - view);
    return at;
}
