// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// The background effects pane's tiles and banners as Teams builds them
// (TASK-0641). `node --test desktop/tests/`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { tiles, banner, offeredTenant, NO_FILTERS, BLUR_ONLY, BLUR_AND_DEFAULT, ALL_FILTERS, applied, quickImages, backgroundsPart, effectsOn, greenScreen, addNew, policyAllows, styleMyRoom } from "../qml/video_backgrounds.mjs";

const img = id => ({ id });
const kinds = list => list.map(x => x.type + (x.data ? ":" + x.data.id : ""));
const base = { tenantOn: true, mandatoryTenant: true, tenant: [img("t1"), img("t2")], ms: [img("m1")], user: [img("u1")] };

test("All filters: the operations, the selected one, then the organization's, Microsoft's and yours", () => {
    assert.deepEqual(kinds(tiles({ ...base, policy: ALL_FILTERS })), ["ops", "tenant:t1", "tenant:t2", "ms:m1", "user:u1"]);
    // The selected one comes first and isn't repeated.
    assert.deepEqual(kinds(tiles({ ...base, policy: ALL_FILTERS, mru: { type: "ms", data: img("m1") } })), ["ops", "ms:m1", "tenant:t1", "tenant:t2", "user:u1"]);
    // No organization images without Teams' flag.
    assert.deepEqual(kinds(tiles({ ...base, policy: ALL_FILTERS, tenantOn: false })), ["ops", "ms:m1", "user:u1"]);
});

test("Blur and default backgrounds: no uploads; Blur only: the organization's alone", () => {
    assert.deepEqual(kinds(tiles({ ...base, policy: BLUR_AND_DEFAULT })), ["ops", "tenant:t1", "tenant:t2", "ms:m1"]);
    assert.deepEqual(kinds(tiles({ ...base, policy: BLUR_ONLY })), ["ops", "tenant:t1", "tenant:t2"]);
    // Without the mandatory-organization flag those policies show none of them.
    assert.deepEqual(kinds(tiles({ ...base, policy: BLUR_ONLY, mandatoryTenant: false })), ["ops"]);
});

test("No filters: None (unless blur is mandatory) and the organization's images", () => {
    assert.deepEqual(kinds(tiles({ ...base, policy: NO_FILTERS })), ["none", "tenant:t1", "tenant:t2"]);
    assert.deepEqual(kinds(tiles({ ...base, policy: NO_FILTERS, mandatoryBlur: true })), ["tenant:t1", "tenant:t2"]);
});

test("A required organization image is the only tile", () => {
    const t = offeredTenant([{ id: "a" }, { id: "b", isRequired: true }], true);
    assert.deepEqual(t.images.map(x => x.id), ["b"]);
    assert.ok(t.required);
    assert.deepEqual(kinds(tiles({ ...base, policy: ALL_FILTERS, required: true, mru: { type: "tenant", data: img("b") } })), ["tenant:b"]);
    // The flag off: everything offered.
    assert.equal(offeredTenant([{ id: "a" }, { id: "b", isRequired: true }], false).images.length, 2);
});

test("Banners: Blur by the org, or managed settings when the policy limits to the organization's images", () => {
    assert.equal(banner({ bannerOn: true, mandatoryBlur: true }), "blur");
    assert.equal(banner({ bannerOn: true, mandatoryTenant: true, tenantOn: true, policy: BLUR_ONLY, tenantCount: 2 }), "custom");
    assert.equal(banner({ bannerOn: true, mandatoryTenant: true, tenantOn: true, policy: ALL_FILTERS, tenantCount: 2 }), "");
    assert.equal(banner({ bannerOn: true, mandatoryTenant: true, tenantOn: true, policy: BLUR_ONLY, tenantCount: 0 }), "");
    assert.equal(banner({ bannerOn: true, required: true }), "custom");
    // Segmentation stopped for good: said first while a background is
    // applied, whatever the policy; not with none (TASK-1084).
    assert.equal(banner({ segmentationStopped: true, applied: "blur" }), "stopped");
    assert.equal(banner({ segmentationStopped: true, applied: "tenant:x", bannerOn: true, mandatoryBlur: true }), "stopped");
    assert.equal(banner({ segmentationStopped: true, applied: "none" }), "");
    assert.equal(banner({ segmentationStopped: false, applied: "blur", bannerOn: true, mandatoryBlur: true }), "blur");
    assert.equal(banner({ bannerOn: false, mandatoryBlur: true }), "");
});

test("What applies: a required image, Blur for None under mandatory blur, Blur for an image no longer offered", () => {
    assert.equal(applied("Microsoft_x", { requiredId: "tenant:b" }), "tenant:b");
    assert.equal(applied("none", { mandatoryBlur: true }), "blur");
    assert.equal(applied("", { mandatoryBlur: true }), "blur");
    assert.equal(applied("Microsoft_x", { mandatoryBlur: true }), "Microsoft_x");
    assert.equal(applied("tenant:gone", { tenantLoaded: true, tenantIds: ["tenant:a"] }), "blur");
    // Before the organization's images load, the choice stands.
    assert.equal(applied("tenant:gone", { tenantLoaded: false, tenantIds: [] }), "tenant:gone");
    assert.equal(applied("", {}), "none");
});

test("Quick pickers: the organization's images, then Microsoft's when the policy shows them", () => {
    const t = [{ id: "tenant:a" }], c = [{ id: "m1" }, { id: "m2" }, { id: "m3" }];
    assert.deepEqual(quickImages(t, c, true, 2).map(x => x.id), ["tenant:a", "m1"]);
    assert.deepEqual(quickImages(t, c, false, 4).map(x => x.id), ["tenant:a"]);
    assert.deepEqual(quickImages([], c, true, 4).map(x => x.id), ["m1", "m2", "m3"]);
});

// Where Teams offers backgrounds and effects at all (TASK-0721; Teams
// 26334.1703.5459.7547's shouldShowBackgroundsPart, its call bar's video
// effects button and pane, useShouldShowGreenScreenSetting and the pane's
// operation items).
const ALL = [NO_FILTERS, BLUR_ONLY, BLUR_AND_DEFAULT, ALL_FILTERS];

test("Quick pickers' Backgrounds part: every policy but No filters, which shows it only with organization images Teams reads", () => {
    for (const policy of ALL) assert.equal(backgroundsPart({ policy }), policy !== NO_FILTERS, policy);
    assert.equal(backgroundsPart({ policy: NO_FILTERS, mandatoryTenant: true, tenantCount: 2 }), true);
    // The images count only while Teams reads them (enableMandatoryTenantBackground).
    assert.equal(backgroundsPart({ policy: NO_FILTERS, mandatoryTenant: false, tenantCount: 2 }), false);
    assert.equal(backgroundsPart({ policy: NO_FILTERS, mandatoryTenant: true, tenantCount: 0 }), false);
});

test("Video effects in a call: video backgrounds on and a policy but No filters, organization images, or an effects app", () => {
    for (const policy of ALL) assert.equal(effectsOn({ policy, videoBackground: true }), policy !== NO_FILTERS, policy);
    // ECS enableVideoBackground off: only organization images or an effects app.
    assert.equal(effectsOn({ policy: ALL_FILTERS, videoBackground: false }), false);
    assert.equal(effectsOn({ policy: ALL_FILTERS, videoBackground: false, mandatoryTenant: true, tenantCount: 1 }), true);
    assert.equal(effectsOn({ policy: NO_FILTERS, videoBackground: true, mandatoryTenant: true, tenantCount: 1 }), true);
    assert.equal(effectsOn({ policy: NO_FILTERS, videoBackground: true, mandatoryTenant: false, tenantCount: 1 }), false);
    // Custom Filters (Teams' video extensibility) keeps them under No filters.
    assert.equal(effectsOn({ policy: NO_FILTERS, videoBackground: true, extensibility: true }), true);
});

test("Green screen: a policy that allows virtual backgrounds, and the preference", () => {
    const on = { policySet: true, greenScreenPref: true };
    assert.equal(greenScreen({ ...on, policy: ALL_FILTERS }), true);
    assert.equal(greenScreen({ ...on, policy: BLUR_AND_DEFAULT }), true);
    assert.equal(greenScreen({ ...on, policy: BLUR_ONLY }), false);
    assert.equal(greenScreen({ ...on, policy: NO_FILTERS }), false);
    // No policy from ECS, or the preference off: none.
    assert.equal(greenScreen({ ...on, policySet: false, policy: ALL_FILTERS }), false);
    assert.equal(greenScreen({ ...on, greenScreenPref: false, policy: ALL_FILTERS }), false);
});

test("Add new: All filters (or no policy) with ECS allowing uploads, never in a quick picker", () => {
    for (const policy of ALL) assert.equal(addNew({ policy, userUpload: true }), policy === ALL_FILTERS, policy);
    assert.equal(addNew({ policy: "", userUpload: true }), true);
    assert.equal(addNew({ policy: ALL_FILTERS, userUpload: false }), false);
    assert.equal(addNew({ policy: ALL_FILTERS, userUpload: true, quickPicker: true }), false);
});

test("Style my room's Decorate tile: the backend's gate, then All filters or no policy (TASK-0778)", () => {
    for (const policy of ALL) assert.equal(styleMyRoom({ styleMyRoom: true, policy }), policy === ALL_FILTERS, policy);
    assert.equal(styleMyRoom({ styleMyRoom: true, policy: "" }), true);
    assert.equal(styleMyRoom({ styleMyRoom: true }), true);
    // The backend's gate (OST's switch, ECS, the Premium seat) off: never.
    for (const policy of [...ALL, ""]) assert.equal(styleMyRoom({ styleMyRoom: false, policy }), false, policy);
    assert.equal(styleMyRoom({ policy: ALL_FILTERS }), false);
});

test("Animated backgrounds are Microsoft's: offered under All filters and Blur and default backgrounds only", () => {
    const ms = [{ id: "a", animated: true }, { id: "s" }];
    for (const policy of ALL) {
        const shown = kinds(tiles({ ...base, ms, policy })).includes("ms:a");
        assert.equal(shown, policy === ALL_FILTERS || policy === BLUR_AND_DEFAULT, policy);
    }
});

test("What applies under the policy: a background it doesn't allow isn't sent (Blur where allowed, else None)", () => {
    const up = "3f2504e0-4f89-11d3-9a0c-0305e82c3301";
    const at = (c, policy, extra) => applied(c, { policy, orgImages: true, ...(extra || {}) });
    assert.equal(at("Microsoft_x", ALL_FILTERS), "Microsoft_x");
    assert.equal(at(up, ""), up);
    assert.equal(at(up, BLUR_AND_DEFAULT), "blur");
    assert.equal(at("Microsoft_x", BLUR_AND_DEFAULT), "Microsoft_x");
    assert.equal(at("Microsoft_x", BLUR_ONLY), "blur");
    assert.equal(at("tenant:a", BLUR_ONLY), "tenant:a");
    assert.equal(at("blur", NO_FILTERS), "none");
    assert.equal(at("Microsoft_x", NO_FILTERS), "none");
    assert.equal(at("tenant:a", NO_FILTERS), "tenant:a");
    assert.equal(at("tenant:gone", NO_FILTERS, { tenantLoaded: true, tenantIds: ["tenant:a"] }), "none");
    assert.equal(at("Microsoft_x", NO_FILTERS, { mandatoryBlur: true }), "blur");
    assert.equal(at("Microsoft_x", NO_FILTERS, { requiredId: "tenant:b" }), "tenant:b");
    assert.ok(policyAllows("none", NO_FILTERS));
    // The organization's images only while it offers them under the policy.
    assert.equal(at("tenant:a", NO_FILTERS, { orgImages: false }), "none");
    assert.equal(at("tenant:a", BLUR_ONLY, { orgImages: false }), "blur");
    assert.equal(at("tenant:a", ALL_FILTERS, { orgImages: false }), "tenant:a");
});
