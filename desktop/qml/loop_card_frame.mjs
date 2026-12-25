// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// Where a Loop card's page frame sits in the card (TASK-1018). Loop picks its
// page's side margins from the width of its own canvas (loopPageContainer,
// view parameters: narrowCanvasThreshold 600, midCanvasThreshold 1024): under
// 600 px they're 24 px, under 1024 px 40 px. Teams' calendar card (605.5 px)
// holds its frame in a box with a 1 px transparent border inside the card's
// 2 px edge, so Loop's canvas is 599.5 px and its margins are 24 px. OST's
// frame was 601.5 px wide (602 once Chromium rounded it), so Loop gave it
// 40 px. desktop/tests/loop_card_frame.test.mjs runs it under Node.

/// Loop's own canvas widths where its margins change.
export const NARROW_CANVAS = 600;

/// The frame's place and size in a card `cardWidth` wide; `calendar` for an
/// invitation's notes card, whose frame is `frameHeight` tall with the
/// transparent border inside it.
export function frameRect(cardWidth, frameHeight, calendar) {
    if (!calendar) return { x: 2.67, y: 50.7, width: cardWidth - 2 * 2.67, height: frameHeight };
    // Chromium sizes the page in whole pixels: rounded down, as the
    // browser's 599.5 px frame gives Loop a canvas under 600.
    return { x: 3, y: 51, width: Math.floor(cardWidth - 6), height: frameHeight - 2 };
}
