---
id: TASK-0778
title: >-
  Decorate (AI backgrounds) and organization meeting backgrounds with Teams
  Premium, as Teams 26334
status: To Do
assignee: []
created_date: '2026-12-13T19:04:00Z'
updated_date: '2026-12-25T02:07:00Z'
labels:
  - calls
  - video-effects
  - parity
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up to TASK-0641, whose live checks ran on a tenant without Teams Premium: Decorate was documented as not available (styleMyRoomEnabled needs Teams Premium; Teams desktop showed no Decorate tile on testpc1, 2026-12-11) and organization backgrounds were checked only with no branding policy. test1/test2/test3 now have Teams Premium (trial until 2027-01-12). Re-read Teams 26334's background effects pane once the licence shows: the Decorate tile's place, its flow (Start with the camera off while choosing, themes Clean up / Fancy / Greenhouse / Celebration / Surprise me, Generate, results, apply), strings and geometry; and, once the coordinator applies a meeting branding policy with background images (a tenant policy change goes through the coordinator), the organization images' order, banners and the 'required' case. Match OST (desktop video effects pane, src/api/meeting_branding.rs, video_backgrounds.mjs).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Decorate is offered in OST where Teams 26334 offers it to a Premium-licensed user, in Teams' place, with Teams' flow, strings and geometry, checked side by side
- [ ] #2 Decorate's generated backgrounds apply to the outgoing video as in Teams (or the generation service OST can't reach is documented with Teams' own request)
- [ ] #3 With a tenant branding policy (through the coordinator), organization backgrounds show in Teams' order with Teams' banners, checked side by side
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- 2026-12-14 01:06-01:12 UTC, Teams 26334 on testpc2 as ost-test2, with Teams Premium active (Meeting options shows its Advanced protection group). Camera: "OBS Virtual Camera" (testinfra test pattern), listed and selected.
  - The pre-join quick picker (button-prejoin-avatar) shows None, Standard blur, two animated backgrounds, and Snap filters.
  - In the meeting: video options flyout, then "More video effects and settings" ("Video effects and settings" pane: Backgrounds None / Standard blur / Add new, 16 images), then "Show all background effects" (77).
  - No Decorate tile or text anywhere, and no data-tid with decorat/style/generat.
  - So, with the licence live, Teams still doesn't offer Decorate to test2 on testpc2. The likely gates (TASK-0641's reading: styleMyRoomEnabled, ECS, a capable device) are still to be read before the next try.
- The meeting branding policy (organization backgrounds) is not live: the admin centre's image upload returns 403 (licensing agent; retry 2026-12-14 about 16:00 UTC).

- Decorate's gate, from Teams 26334's calling-custom-video-backgrounds-panel chunk on Microsoft's CDN (read 2026-12-14 01:30 UTC). styleMyRoomEnabled is true when all of these hold:
  1. ECS Calling.enableDecorateMeetingBackground is on (Microsoft's rollout setting).
  2. Work accounts: if ECS Host.enableLicenseCheckForTeamsPremium is on, the licence details' isTPManagement must be true (the Teams Premium seat; OST reads it in backend.rs premium_view). Personal (life) accounts use consumerLicenseDetails.decorateMeetingBackgroundEnabled instead.
  3. If ECS Ai.enableDecorateMeetingBackgroundAiAccessPolicyCheck is on, Teams' GraphQL aiAccessPolicy (mandatoryDecision and per-policy status, decided by the service) must allow feature "decorate_meeting_background".
- The panel then shows Decorate's buttons only while the video-filters policy is AllFilters or unset (_shouldShowStyleMyRoomButtons). There is no device or GPU check on this path.
- The upsell (decorateMeetingBackgroundUpsellEnabled) is for personal accounts only.
- Next: read the three ECS values through OST's backend.ecsSetting, and isTPManagement, for a Premium user.

- ECS as OST reads it for ost-test5 (same tenant; backend.ecsSetting, 2026-12-14 02:34 UTC):
  - host.enableLicenseCheckForTeamsPremium "true";
  - calling.enableDecorateMeetingBackground not set by ECS (Teams' built-in default applies);
  - ai.enableDecorateMeetingBackgroundAiAccessPolicyCheck not set.
  So with test2's Premium seat (isTPManagement) in place, Decorate hinges on the calling switch's default and Microsoft's rollout for this tenant. The tenant can't change that. The default's value isn't in the entry bundle; still to find.

- 2026-12-21, Decorate's default, from Teams 26334.1703.5459.7547's code (its hashed assets, kept local):
  - The gate (module 478241, the hook the panel uses): ECS Calling enableDecorateMeetingBackground must be on. Then, for a work account, either the Premium licence check is off or isTPManagement holds. If ECS Ai.enableDecorateMeetingBackgroundAiAccessPolicyCheck is on, the AI access policy must also allow "decorate_meeting_background".
  - The commercial cloud's prod config sets enableDecorateMeetingBackground to [{value: false}]. It isn't a policy-backed setting (async-entry's policy map doesn't name it).
  - ECS didn't set it for the tenant (read 2026-12-14). So Teams offers Decorate to no one here, Premium or not, until Microsoft's ECS turns it on for the tenant. That matches what was seen live: no Decorate tile for test2 with the licence active.
  - OST has no Decorate either, so the two match today. Building Decorate's flow (generateMeetingBackgroundImages) can't be checked side by side until ECS turns it on. AC #1 and #2 wait for that; re-read ECS calling.enableDecorateMeetingBackground for a test account before starting them.
- AC #3 (organization backgrounds under a tenant branding policy) is a tenant-wide setting. Per the coordinator (2026-12-21), it goes to Randy, not to the coordinator's per-user test policies.

- 2026-12-21/22, the tile was seen, and the gate above was incomplete (Teams 26334.1703.5459.7547):
  - s56 (2026-12-21 12:30 UTC, testpc2, ost-test2): under Teams' stale cached AllFilters, its effects pane showed a Decorate tile (data-tid style-my-room-entry-button). ost-test1 had one too. The 12-14 reading said no one here could get it.
  - s57 (OST's own ECS read for ost-test2): calling.enableDecorateMeetingBackground unset, host.enableLicenseCheckForTeamsPremium "true", ai's check unset, isTPManagement true.
  - s63 (2026-12-22 05:47 UTC, Teams desktop's in-memory settings for ost-test2, read-only over CDP): calling.enableDecorateMeetingBackground false, host.enableLicenseCheckForTeamsPremium true, ai.enableDecorateMeetingBackgroundAiAccessPolicyCheck unset. So the Decorate switch is off in Teams too, and it isn't what put the tile up.
  - The real gate, re-read in the calling-custom-video-backgrounds-panel chunk: the panel's wrapper sets styleMyRoomEnabled = (module 478241, the Decorate gate above) OR (module 824728, Style my room). Module 824728 is ECS Calling.enableStyleMyRoom, plus isTPManagement when ECS Host.enableLicenseCheckForTeamsPremium is on. The tile ("calling_style_my_room_button", the panel type StyleMyRoomEntry) then shows while the video filters policy is AllFilters or unset. With either path on, the wrapper also loads the saved generated images (userVideoBackgroundImagesV2, category STYLE_MY_ROOM) and the theme list (styleMyRoomThemeList).
  - So test2 and test1 most likely get the tile through Calling.enableStyleMyRoom with their Premium seats. Next: read calling.enableStyleMyRoom in Teams' memory and through OST's ECS before building anything. AC #1's "Decorate" is this Style my room entry for these accounts.
  - The Premium upsell tile is a third, separate tile (data-tid decorate-meeting-background-upsell-entry-button).

- 2026-12-22: OST's cached ECS replies (testpc1 and testpc2, every profile, 2026-12-09 to 12-22, including ecs-meetx2.json for ost-test2 and ecs-meetx1.json for ost-test1) all have calling.enableStyleMyRoom true and no enableDecorateMeetingBackground. With the Premium seats (isTPManagement), that is the Style my room path, which matches the tile seen in s56. Teams' in-memory value is still to be read in the next slot.

- 2026-12-22, build plan for the tile test1 and test2 get (Style my room, labelled "Decorate"), from Teams 26334.1703.5459.7547's hashed assets (kept local; strings resolved from the en-us locale by Teams' own key hash). Teams' in-memory enableStyleMyRoom is to be confirmed in the next slot before building past this plan.
  - When it shows: styleMyRoomEnabled (Decorate's gate OR Style my room's: ECS Calling.enableStyleMyRoom, plus isTPManagement while Host.enableLicenseCheckForTeamsPremium is on), and the video filters policy is AllFilters or unset.
  - Where: the Backgrounds operations row, after Standard blur and before Add new. It appears in the pre-join quick picker, the video flyout (Camera ▾) and the effects pane. With either path on, the saved generated backgrounds (category STYLE_MY_ROOM) join the grid, each marked with Style my room's icon.
  - The tile (data-tid style-my-room-entry-button, role menuitem):
    - label and aria-label calling_style_my_room_button, "Decorate";
    - icon: one of two bundled Fluent icons (606993's jVd while ECS enableDecorateMeetingBackground is on, otherwise Iyh), size large in the quick picker and side pane, larger elsewhere; the glyph's name is to be taken from a live grab;
    - its own Light, Dark and Contrast styles (buttonIsStyleMyRoomEntry*), to measure live;
    - disabled, or disabled-focusable with the video effects' disable reason as its tooltip, as the other tiles are.
  - What it opens: it closes the flyout and toggles the side pane with infoPaneType "stylemyroom" (the style-my-room chunk):
    - Titles: "Video effects and settings" (or "Video settings" / "Effects and avatars"), with the sub-header "Decorate your background".
    - A confirmation: "Your meeting video would be turned off as you generate, preview and select a background effect." with Start.
    - A frame capture of your camera (CaptureVideoFrame, with a timeout).
    - "Choose a theme": the themes come from the styleMyRoomThemeList query (ECS styleMyRoomThemesCdnUrl; the names localised through ECS styleMyRoomMoodIdI18nKeyMap).
    - "Generate backgrounds", then "Select to preview" over the generated images (alt "Generated Image", a More Options menu), with Save background, Generate more, and Clear (aria "Clear all generated backgrounds").
    - The error "Something went wrong" / "We ran into a problem generating options. Try again in a few minutes." with Try again.
    - Back: "Go back to backgrounds panel", "Go back".
    - Apply: ApplyBackground with imageProvider styleMyRoom; saving goes through SaveUserBackgroundImages and PersistGeneratedImages; Clear through DeleteImagesByCategory.
  - The service: a multipart POST (image = the captured frame, args = {"theme_id": ...}, enableVisibleWatermark, Accept-Language, x-ms-request-id) to the middle tier's region (regionGtm middleTier, the middle-tier auth resource) at ECS Calling.styleMyRoomURL. OST's cached ECS has "/beta/cleanMyRoom/score" for it. The answer is a PNG.
  - Build order:
    1. The tile behind both gates, with the policy rule and unit tests. It opens a pane that says what isn't built yet.
    2. The pane's static flow with its strings.
    3. Frame capture from OST's own camera pipeline.
    4. Themes and generation against the service.
    5. Saved images in the grid.
    Each step's look is checked side by side with test2 in a slot; generation needs a real camera frame or the test pattern.

- 2026-12-22, the coordinator's conditions for building Style my room:
  - A camera frame leaves the PC only after the user confirms with Teams' own wording, never before and never in the background. A test pins this: no request without the confirm. The frame isn't logged or written to disk beyond what the feature saves for the user.
  - Tests and captures use the virtual camera's room picture, never a real camera.
  - The live service needs the Premium seats, and the trial ends 2027-01-12. So capture early everything that needs the service: the request and reply shapes (scrubbed), errors, limits, and Teams' pane in Light, Dark and High contrast.
  - The first PR is the gated tile and the static pane. The tile stays behind a flag until generation works, so it never shows while its pane does nothing.
- 2026-12-22, AC #3 plan (organization backgrounds), per user and in its own slot. It needs no tenant-wide change:
  - Since 2026-12-15, ost-test1, ost-test2 and ost-test3 each have the per-user meeting customization policy "OST test branding" (its organization backgrounds: the 2 images seen in s49, s52 and s56); Global is untouched.
  - Phase A (no change at all): under AllFilters, compare Teams desktop and OST as ost-test2 side by side, in Light, Dark and High contrast:
    - the order of the organization's images against Microsoft's and your own uploads;
    - their labels and any banner;
    - the pre-join picker, Camera ▾, the pane and "Show all".
  - Phase B, one change: test-infra creates a test-only copy of "OST test branding" that differs only in marking one organization image as the default or required one (the field New-CsTeamsMeetingBackgroundImage offers; test-infra reads its parameters first). It is granted to ost-test2 only, with the revert armed as a systemd timer before the grant and a read-back after.
    - Compare: the image applied at join, whether None and other backgrounds can still be picked, the "managed by your organization" banner, and the order.
    - Teams' policy cache is cleared first, as in s56.
  - Clean-up: the grant reverted to "OST test branding" and read back, the copy deleted, and Teams left on Light.

- 2026-12-22 slot A (testpc2, ost-test2, Teams 26334.1708.5530.6563, Light, OBS virtual camera showing a drawn room; no real camera): Teams' own Decorate measured.
  - No terms or consent prompt. In pre-join Teams skips the "Your meeting video would be turned off..." confirmation and opens the generation view directly.
  - Tile: 3rd after None and Standard blur; pre-join quick picker 74x42 (None, Standard blur, Decorate, one image at a 480 px card), pane 88x50. Background linear-gradient(135deg, #E7F2DA, #F3D6D8, #C5CBFA), radius 2; ImageEdit 20 regular icon (enableDecorateMeetingBackground false), 7.5 px from the top in the pane; label 10/12 semibold #242424. The camera menu has no effects.
  - View: back button 32x32 (aria "Go back to video extensibility panel", "Go back" once generating); "Decorate your background" 14/20 regular; own video 330x186; "Choose a theme" 12/17 semibold; radio chips Clean up (selected), Fancy, Greenhouse, Celebration, Surprise me: 24 px, full radius, 12/16, padding 3x8, selected = brand fill and white text, others 1 px #D1D1D1; "Generate backgrounds" full width, 32 px, brand fill, radius 4.
  - Settings in memory: enableStyleMyRoom true, enableDecorateMeetingBackground false, enableLicenseCheckForTeamsPremium true, limits 100/200, parallel 2, URL /beta/cleanMyRoom/score, themes CDN /evergreen-assets/stylemyroom/themes.json, InMeeting/ClearEffects/Enhancement/TextureStreamPreview false, moods clean_up, fancy, greenhouse, hearts, celebration, surprise.
  - Service: Generate sends 2 parallel multipart POSTs to teams.microsoft.com/api/mt/part/<region>/beta/cleanMyRoom/score (authorization + x-skypetoken); each returned 200 image/png about 400 KB in 3-4 s. Teams then showed its progress bar about 3 min and fell back to the theme chooser with no results and no error. With the call blocked Teams went straight back to the chooser, again with no error.
- 2026-12-22 slot B (same PC, account and build; virtual camera only): high contrast and Dark measured, one generation in Dark (none in HC).
  - HC tile: black with a 1 px white ring (box-shadow), no gradient, white icon and label. HC view: white text; the selected chip is white with black text, the others have a white border; Generate is white with black text.
  - Dark tile: #333333 under the same gradient at 50% alpha, white icon and label. Dark view: the selected chip and Generate are the dark brand colour with black text, the other chips have a 1 px #666666 border, the chip group is on #1F1F1F.
  - Request: the same 2 parallel POSTs; each multipart body has `image` (Blob image/jpeg, 61,736 bytes, the same frame in both), `args` (Blob application/json, 52 bytes) and `enableVisibleWatermark` (string "false"). Each returned 200 image/png in 3-4 s: 896x512 RGB, opaque, the whole room redrawn in the theme (not a layer).
  - Results view: "Select to preview" 12/24 semibold and "Clear" (aria "Clear all generated backgrounds", outline, 24 px; local only, no network call, back to the theme chooser); two thumbnails 158.5x89, radius 2, role menuitemcheckbox, aria "<theme>-<8 hex>", the selected one with a 2 px brand ring and a 12 px check; "Generate more" (outline, 32 px); "Apply and save background" (brand fill, 32 px).
  - Teams' console showed nothing specific to Style my room. Which native (chrome.webview) messages belong to it is still open; Apply and save and its storage calls are not captured yet.
  - Deliberate difference: in slot A (Light) the call returned 200 twice and Teams then fell silent (progress about 3 min, then back to the chooser with no results and no error); with the call blocked it also showed no error. OST follows Teams' view, calls and limits, and shows a clear error of its own (failed call, unreadable result or timeout) where Teams shows none.

- 2026-12-23 H3 (OST harness, merged tree, testpc2, camera off; Teams 26334.1708.5530.6563 for comparison): the view, the line before Generate and before Generate more, the theme choice sending nothing (asks/stills/requests 0/0/0), OST's error and the Decorate tile (gradient Light/Dark, HC ring) pass in light, dark and high contrast. The results view was not pictured (grabbed on the same tick as the change); the harness now waits a tick.
- 2026-12-23 06:52 UTC, Teams 26334.1708.5530.6563 on testpc2 as ost-test2, Light, Fancy: one Generate press sent no cleanMyRoom call and built no form. Teams' preview showed no frames from the OBS picture, and Teams logged two unhandled rejections and sent SlimCorePIE.CallHandlerLeaveCall 7 s later, then went back to the chooser with no error. Not retried. Apply and save is still not captured.

- 2026-12-23 23:20-23:32 UTC, Teams 26334.1708.5530.6563 on testpc2 as ost-test2 (Light, the OBS picture of the drawn room, after testpc2's restart):
  - Why the preview stays white (read only, nothing changed): Windows' camera switches are Allow for the user, desktop apps and the machine, but Teams' own package (MSTeams_8wekyb3d8bbwe) is "Prompt" for the camera and "Deny" for the microphone; no policy is set. The OBS picture reaches another app (testdev selftest campicture: 1280x720 frames). Teams' pre-join shows no <video> or <canvas> with frames (frames.js: none visible). So no Generate was pressed, and Apply and save, its calls and the delete are still not captured.
  - Teams' Start in a meeting (Meet now, test2 alone, camera on): Start (data-tid style-my-room-notification-page-confirm-button, its aria-label is the confirmation text) turns the meeting camera off at once ("Turn camera on" shown); Go back leaves it off (still off 16 s later). OST does the same.
  - The Decorate preview box has no edge in Teams: its containers have no border, radius or shadow, and no high contrast or forced-colors rule names them. OST's box stays without one.

- 2026-12-24 00:20-00:29 UTC, Teams 26334.1708.5530.6563 on testpc2 as ost-test2 (Light, the OBS picture of the drawn room, Meet now pre-join, Fancy):
  - Correction to the 23:20 note: Teams draws the camera preview natively, outside the WebView, so DevTools pictures and frames.js always show it white. A picture of the window itself (PrintWindow) shows it. With Teams' camera switch set from Prompt to Allow (coordinator-approved; the microphone stays Deny), the pre-join showed the OBS picture, and Teams' selected camera was "OBS Virtual Camera". The window was not pictured natively before the switch, so this does not show whether Prompt alone kept the preview white.
  - Generate (pressed once): 2 POSTs to /beta/cleanMyRoom/score (each seen in two DevTools sessions), answered 200 with 476546 and 492349 bytes. Teams keeps both results on the PC at once, under LocalCache\Microsoft\MSTeams\Backgrounds\Style My Room\Temp\<uuid>.png, <uuid>_thumb.png and <uuid>.json (50 bytes). The first result is selected (aria-checked); the tiles are labelled "<Mood>-<first 8 hex of the uuid>" (e.g. "Fancy-1b7136b3").
  - Apply and save: no calls that write; only GETs of the stock background thumbnails. Teams moves the chosen result's three files from Temp to Style My Room\Generated (same names and sizes), deletes the other result and the Temp folder, and goes back to the Backgrounds pane. The saved picture appears as the first custom tile, "Fancy-1b7136b3 background effect" (data-tid background-effect-Fancy-1b7136b3), is selected, and is used in the preview at once.
  - Delete: the tile's menu (right click; aria-haspopup) has one item, "Remove". It asks nothing and makes no calls. The tile goes, the background goes back to None, and the three files in Generated are deleted (the Style My Room and Generated folders date from 2026-12-15 and stay). Decorate opens again at "Choose a theme" with nothing from before.
  - So saving and deleting happen only on the PC: a second PR can save the chosen PNG into OST's own background folder and remove it there, with nothing sent to the service.

- 2026-12-24 20:50 UTC slot s2050 (linuxlt, OST harness build sha 23cd94e7, ost-test1 signed in fresh via ost-signin, the drawn room as the only camera pipewire:meetx-s2050cam): the Decorate tile showed (styleMyRoom true, policy AllFilters), Fancy chosen, Generate pressed once. OST sent one still and 2 calls; both were answered HTTP 424 (Failed Dependency), so there were no pictures and OST showed its service error. Teams' calls for the same request returned 200 image/png (2026-12-22 and 12-24 00:20 on testpc2 as test2). So the 424 is the cause to chase: what OST's request differs in from Teams' (its headers, or the multipart parts and their types). The 11:05 slot's second try with Teams' client headers (--style-my-room-client-headers) was not run this time. No uploads before or after (0 files), linuxlt muted.

- 2026-12-24 comparison of OST's request with Teams' captured one, after s2050's HTTP 424. Teams' side is from testpc2 (12-22 13:32, 12-24 00:25). OST's side is from mock-server tests that pin the whole request (ghbuild run 51670507176, 26 style_my_room tests green).
  - Same in both: the URL (POST {mt}/beta/cleanMyRoom/score, no query), the part order and names, filename "blob" with image/jpeg and application/json, args 52 bytes, and enableVisibleWatermark "false".
  - Different: args' theme_id. Teams sends one theme of the mood from its themes list (ECS calling.styleMyRoomThemesCdnUrl /evergreen-assets/stylemyroom/themes.json on statics.teams.cdn.office.net), a different one in each of its two parallel calls. For Fancy it sent Opulence 896c257c… and Boutique 2408a2c3…. OST sent the mood's own id (Fancy 0872e36a…) in both calls. That is the lead for the 424. Fixed on task-0778-save (6f31c118e, local): the list is read first, two different themes of the mood are picked at random, and nothing is sent if the list can't be read or lacks the mood.
  - How Teams picks two themes from a mood with more than two isn't known. The captured Fancy has exactly two, and Teams sent both. OST picks at random.
  - The still: Teams sent 1280x720 (61,736 bytes, quality not known). OST sent 896x512 at quality 90 and now sends 1280x720 at quality 90. The drawn room at quality 90 with 4:2:0 encodes to about 62 KB, consistent with Teams' size.
  - Headers: Teams' names were captured, their values weren't. OST now sends the ones it can derive: x-ms-client-type cdlworker (Teams' worker value on its other middle-tier calls), x-ms-request-id (new per call), x-ms-session-id (per run) and Accept-Language (the app language). Left out because their values aren't known: x-ms-client-version, x-ms-client-caller, x-ms-object-id, Referer, User-Agent, sec-ch-ua, sec-ch-ua-mobile and sec-ch-ua-platform.
  - Next: a live Generate with the fixed request (a 20-minute slot, before the Premium trial ends 2027-01-12). If it still answers 424, try the picture Teams got a 200 with.

s0205 (2026-12-25 02:05 UTC, linuxlt, harness build of task-0778-save d81ee823b, sha256 2613d842…, ost-test1, drawn room as the only camera, one Generate): with one theme id per call from the mood's themes in themes.json (Fancy: Boutique 2408a2c3-f6cb-4f5f-b16f-4824cfeaf21c and Opulence 896c257c-8d51-4fa6-962e-70b17bd2df2a) both calls answered HTTP 200 image/png (457,268 and 440,756 bytes), where s2050 with the mood's own id got 424 twice. The still went out at 1280x720, 61,255 bytes (read from the JPEG). The pane showed both results; Apply and save added one upload, chosen as the background, and the pre-join preview showed it in use (shot-live-in-use-1/2); removing it left the uploads as before (0) and the background None. The harness's closing 'done' line didn't print because the run's screenshot timer quit OST first (exit 0); the steps before it all logged. Not ticked: #2 asks for the background on the outgoing video as in Teams, which needs a side-by-side check in a call. Evidence (local): ~/.cache/ost-agents/meetx/s0205/run.log, smrl.txt, shot-live-*.png.
<!-- SECTION:NOTES:END -->
