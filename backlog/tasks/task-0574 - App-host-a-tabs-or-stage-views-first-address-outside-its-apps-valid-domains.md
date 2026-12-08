---
id: TASK-0574
title: >-
  App host: a tab's or stage view's first address outside its app's valid
  domains
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-06T04:13:00Z'
updated_date: '2026-12-08T00:41:00Z'
labels:
  - security
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the Q25 re-audit (preview #1; TASK-0572 did the task-module part). OST frames a tab's contentUrl or a stage view's address and treats its origin (app_host.js firstOrigin) as the app's, even when it isn't on the app's validDomains, so that page gets getContext, authentication.getUser and the app frame's own NAA answers (SSO tokens, joined teams and chat members are already checked against valid domains in the backend). Teams documents the validDomains rule for dialogs; for tabs it checks contentUrl at setSettings (OST does too, M-02.2c), but a tab made another way (Graph) or a stage view may carry another address. Microsoft's own file-viewer tabs (Excel, Word, PowerPoint), Calendar stage views, Copilot SSR, OneNote and Whiteboard may rely on today's behaviour.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Teams desktop measured (testpc1/testpc2, test accounts) with a tab whose contentUrl is off its app's validDomains: whether it frames it and which TeamsJS calls it answers
- [ ] #2 OST matches it: a first address outside the app's valid domains gets no account answers or NAA tokens beyond what Teams gives, and Microsoft's first-party tabs and stage views still work (checked live)
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Read Teams client code for how it frames an app address (tryFormatAndGetValidUrl) and measure live with a Graph-made tab whose contentUrl is off the app's valid domains.
2. app_host.js validFirst: tabs and stage views frame only an address on the app's valid domains (domains include tab and connector hosts).
3. Tests + live check of first-party tabs and stage views.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Teams client code: performFrameLoad -> getFormattedUrl -> tryFormatAndGetValidUrl (module 775554 `_`): the formatted address must match the app's valid domains (validDomains + configurable configurationUrl hosts + static contentUrl hosts + connector configurationUrl host), else "Url is invalid" and no frame.
- Live, Teams desktop 26334 on testpc1 (ost-test1): a OneNote tab made with Graph in OST Test Team / OST test channel 2 with contentUrl https://example.com/?ost=0574 shows "There was a problem reaching this app" with Retry; no iframe is created and no TeamsJS call is made or answered.
<!-- SECTION:NOTES:END -->
