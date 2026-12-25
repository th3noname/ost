// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// The background tiles and policy banners of Teams' background effects
// pane, as Teams builds them (TASK-0641; Teams 26304's video backgrounds
// bundle: `_getGridContentMetaDataBasedOnPolicy` and
// `_getManagedBackgroundMessageKey`, read on 2026-12-11). The policy is
// the tenant's video filters mode, which Teams reads as the ECS calling
// setting customVideoBackgroundsFilterByPolicy.

/// Teams' video filters modes.
export const NO_FILTERS = "NoFilters";
export const BLUR_ONLY = "BlurOnly";
export const BLUR_AND_DEFAULT = "BlurAndDefaultBackgrounds";
export const ALL_FILTERS = "AllFilters";

/// The tiles in order: "ops" (None, Blur, Add new as the policy allows),
/// then the backgrounds as {type, data}: "mru" is the selected one, put
/// first; "tenant" your organization's, "ms" Microsoft's, "user" yours.
/// `o`: {policy, tenantOn (enableTenantMeetingBackgroundImages),
/// mandatoryTenant (enableMandatoryTenantBackground), required (an
/// organization image is required: only those are offered),
/// mandatoryBlur, mru: {type, data} or null, tenant, ms, user}.
export function tiles(o) {
    const id = x => x && (x.id || x.imageId);
    const mru = o.mru || null;
    const notMru = list => (list || []).filter(x => !mru || id(x) !== id(mru.data));
    const tenant = notMru(o.tenant).map(data => ({ type: "tenant", data }));
    const ms = notMru(o.ms).map(data => ({ type: "ms", data }));
    const user = notMru(o.user).map(data => ({ type: "user", data }));
    const orgShown = !!o.mandatoryTenant && !!o.tenantOn;
    const out = [];
    if (o.required && mru && mru.type === "tenant") return [mru];
    switch (o.policy) {
    case NO_FILTERS:
        if (!o.mandatoryBlur) out.push({ type: "none" });
        if (orgShown && mru && mru.type === "tenant") out.push(mru);
        if (orgShown) out.push(...tenant);
        break;
    case BLUR_AND_DEFAULT:
        out.push({ type: "ops" });
        if ((orgShown && mru && mru.type === "tenant") || (mru && mru.type === "ms")) out.push(mru);
        if (orgShown) out.push(...tenant);
        out.push(...ms);
        break;
    case BLUR_ONLY:
        out.push({ type: "ops" });
        if (orgShown && mru && mru.type === "tenant") out.push(mru);
        if (orgShown) out.push(...tenant);
        break;
    default: // AllFilters
        out.push({ type: "ops" });
        if (mru) out.push(mru);
        if (o.tenantOn) out.push(...tenant);
        out.push(...ms);
        out.push(...user);
    }
    return out;
}

/// The banner under the pane's header (Teams'
/// enableManagedBackgroundEffectsBanner): "blur" ("Your org sets
/// background to Blur unless something else is selected."), "custom"
/// ("Some settings are managed by your organization.") or "". First,
/// whatever the policy: "stopped" when person segmentation stopped with a
/// background applied, which then covers the whole video, you included
/// (TASK-1084).
export function banner(o) {
    if (o.segmentationStopped && o.applied && o.applied !== "none") return "stopped";
    if (!o.bannerOn) return "";
    if (o.mandatoryBlur) return "blur";
    if (o.required || (o.mandatoryTenant && o.tenantOn && o.policy !== ALL_FILTERS && (o.tenantCount || 0) > 0)) return "custom";
    return "";
}

/// The organization's images Teams offers: all of them, or only the
/// required ones when one is required (enableRequiredTenantBackground).
export function offeredTenant(images, requiredOn) {
    const list = images || [];
    const required = !!requiredOn && list.some(x => x && x.isRequired);
    return { images: required ? list.filter(x => x && x.isRequired) : list, required };
}

/// Whether the video filters policy lets `c` ("none", "blur", "tenant:…",
/// a catalog id or an upload's uuid) apply, as its tiles offer them
/// (TASK-0721; video_effects::policy_allows is the same rule). The
/// organization's images count under a restricted policy only while it
/// offers them there (`orgImages`: mandatoryTenant and tenantOn).
export function policyAllows(c, policy, orgImages) {
    if (!policy || policy === ALL_FILTERS || c === "none") return true;
    if (c.indexOf("tenant:") === 0) return !!orgImages;
    if (policy === NO_FILTERS) return false;
    if (policy === BLUR_ONLY) return c === "blur";
    if (policy === BLUR_AND_DEFAULT) return !/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(c);
    return true;
}

/// The background that applies, as Teams' useGetBackgroundEffect works it
/// out: the required organization image whatever was chosen; Blur for an
/// organization image the organization no longer offers (once its images
/// have loaded); then what the policy allows (else Blur where it allows
/// Blur, else None); then Blur for None while blur is mandatory. `o`:
/// {requiredId, mandatoryBlur, tenantLoaded, tenantIds, policy, orgImages}.
export function applied(current, o) {
    let c = current || "none";
    if (o.requiredId) return o.requiredId;
    if (c.indexOf("tenant:") === 0 && o.tenantLoaded && (o.tenantIds || []).indexOf(c) < 0) c = "blur";
    if (!policyAllows(c, o.policy, o.orgImages)) c = policyAllows("blur", o.policy, o.orgImages) ? "blur" : "none";
    if (o.mandatoryBlur && c === "none") return "blur";
    return c;
}

/// The quick pickers' images (pre-join, the video flyout): the grid's
/// images in its order, the first `n`.
export function quickImages(tenantShown, catalog, showCatalog, n) {
    return (tenantShown || []).concat(showCatalog ? (catalog || []) : []).slice(0, n);
}

// Where Teams offers backgrounds and effects at all, by the policy (Teams
// 26334.1703.5459.7547, read from its code 2026-12-21; TASK-0721). Teams
// counts your organization's images for these only while it reads them
// (ECS enableMandatoryTenantBackground). `o`: {policy, mandatoryTenant,
// tenantCount, videoBackground (ECS enableVideoBackground), extensibility
// (Teams' video effects apps: OST's Custom Filters), policySet (the policy
// came from ECS), greenScreenPref (ECS enableGreenScreenVideoEffect-
// Preference), userUpload (ECS enableVideoBackgroundUserUpload)}.
function orgImages(o) { return !!o.mandatoryTenant && (o.tenantCount || 0) > 0; }

/// The quick pickers' Backgrounds part (pre-join and Camera ▾): not under
/// No filters, unless the organization has images (Teams'
/// shouldShowBackgroundsPart).
export function backgroundsPart(o) { return o.policy !== NO_FILTERS || orgImages(o); }

/// Video effects are offered in a call: the call bar's and More's "Video
/// effects and settings", the pane's title and its Video effects tab.
/// Otherwise they're "Video settings" (with avatars "Video settings and
/// avatar") and the pane opens on Settings (Teams' oU and the pane's tabs).
export function effectsOn(o) { return (!!o.videoBackground && o.policy !== NO_FILTERS) || orgImages(o) || !!o.extensibility; }

/// Green screen (its Settings row, the pane's "Green screen settings"):
/// only with a policy that allows virtual backgrounds, neither No filters
/// nor Blur only (Teams' useShouldShowGreenScreenSetting; no policy, none).
export function greenScreen(o) { return !!o.policySet && o.policy !== NO_FILTERS && o.policy !== BLUR_ONLY && !!o.greenScreenPref; }

/// Add new: in the pane only (not the quick pickers), under All filters
/// (or no policy) with ECS allowing your uploads (Teams'
/// _getBackgroundsOperationItemsMetaDataBasedOnPolicy).
export function addNew(o) { return !o.quickPicker && (!o.policy || o.policy === ALL_FILTERS) && !!o.userUpload; }

/// Teams' Style my room entry ("Decorate", TASK-0778): offered (the
/// backend's gate: OST's switch, ECS enableStyleMyRoom and the Premium
/// seat) and the video filters policy AllFilters or none
/// (`_shouldShowStyleMyRoomButtons`). It sits after Blur, in the quick
/// pickers too.
export function styleMyRoom(o) { return !!o.styleMyRoom && (!o.policy || o.policy === ALL_FILTERS); }
