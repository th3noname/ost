---
id: TASK-1082
title: >-
  Share this file to a chat or channel: say when its members can't open the
  file, as Teams does
status: To Do
assignee:
  - '@callbar'
created_date: '2026-12-24T06:57:00Z'
updated_date: '2026-12-24T11:41:00Z'
labels:
  - parity
  - desktop
  - files
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up to TASK-1070 (2026-12-24, coordinator). Share this file's access check (ShareFileDialog.qml checkAccess / blocked) only looks at picked people (their UPNs to sf:access), so with a chat or channel picked it checks nobody, and nobody hears that some of its members can't open the file.
What Teams 26334 does (read in its code, hashed-assets 583258 and content-card-container, the posted file card's permission check): the check isn't in the share dialog. The file card posted in the chat runs a permission check for its thread and message (enableNewPermissionUI + enablePersistPermission, view mode, chat consumer, not while sending). While checking it shows files_permission_check_loading_banner_message. When members lack access it shows a prompt with a Give access button: files_giveAccessPromptChat for a chat thread, otherwise files_giveAccessPrompt; files_ext_sharing_no_access_warning when only external people lack it; the psl_without_individual_access messages as they are. Granting for a chat too big for per-person grants shows the info files_psl_chat_too_big_permission_description ("Only {{limit}} people in this chat will get access. Others will have to request access."). A failed grant shows files_permission_not_granted. For recap shares Teams expands a picked group chat to its members (groupChatMembers) for the grant.
OST at 14861816f: no such check on a sent file card.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 With a chat or channel picked, or on the file card the share posts there, OST says when members of that chat or channel can't open the file and offers Give access, with Teams' texts
- [ ] #2 Give access grants the chat's members (Teams' limit for a big chat, with its info line), and a failed grant says so
- [ ] #3 Tests: a chat whose members all have access (no prompt), one with a member without access (prompt, Give access), a big chat (the limit line); each red without the change
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-24 ~09:55 UTC, Teams 26334's check, read in its code (precompiled-shared-worker SharepointShareService, r_data-resolvers-browser-files, 322383, 583258):
- The card asks a client GraphQL query, filePermissionWarning (input: scope, objectUrl, shareUrl, members = the thread's FileChatUsers {objectId, email, userType…}, channelThreadType, guest/external/anonymous flags). getFilePermissionWarnings answers with a label, in this order:
  - no label when the scope is one where no check is needed (_shouldSkipPermissionCheck: no scope, no URL, no recipients, or the org/anyone kinds without guests);
  - guest/external/anonymous labels;
  - _evaluatePSL: hidden emails, and a link with no share URL in a group chat (more than 2 recipients) = files_messages_sharelink_psl_without_future_access;
  - more recipients than checkAccessRecipientsLimit (prod config: 30): files_messages_sharelink_psl_without_future_access_chat_too_big, or no label;
  - otherwise one request: POST {site}/_api/v2.0/shares/{encoded share or object URL}/permission/checkAccess with {recipients}; each value has hasAccess, canRead, canWrite, canBeInvited. If any recipient lacks access, _getFinalWarningText gives files_messages_sharelink_psl_without_individual_access (1:1), …_without_full_and_future_access (group chat), and the write variants for edit links; a channel gets getWarningsForChannel's labels.
- The card (583258) maps the label to its prompt: files_giveAccessPromptChat (thread type Chat) or files_giveAccessPrompt, plus files_giveAccessBtn when the label has an action; files_ext_sharing_no_access_warning when only externals lack access; the psl_without_individual_access(_generic) texts as they are.
- Give access: when the grant was cut to a limit, its success is the info line files_psl_chat_too_big_permission_description with {limit}. The prod config has inviteApiUserPayloadLimit 100 and checkAccessRecipientsLimit 30. A failed grant shows files_permission_not_granted.
- OST already has SharePoint's CheckPermissions (api::sharing::check_access, by UPN) for picked people. The chat's members come from thread_member_ids.
- Next: the grant request (shareFiles / _inviteShareLink with the members), then the code.

2026-12-24 ~10:30 UTC, more from Teams 26334:
- Texts (main-locale-en-us; the keys are hashed, so they're matched by content and position):
  - "Give access" (files_giveAccessBtn);
  - "Some people can't access this item." twice in a row (files_giveAccessPromptChat / files_giveAccessPrompt);
  - "Checking permissions ..." (files_permission_check_loading_banner_message);
  - "Permissions not granted" (files_permission_not_granted);
  - "Only {{limit}} people in this chat will get access. Others will have to request access." (files_psl_chat_too_big_permission_description);
  - the chiclet's own "People in this chat can view/edit this item" and "One or more people can't access this item".
- Give access is the share link's invite: POST {site}…/invite with {recipients, roles, requireSignIn}. With enableInviteCallRecipientsLimitForAllPermissions or the call limit checks, the recipients are cut to inviteApiUserPayloadLimit (prod 100).
- Flags: in config-prod, enableNewPermissionUI is false by default (the card-level check needs it and enablePersistPermission). The tenant's ECS values decide whether Teams shows the card check at all; read them from OST's kept ECS on a test PC before building the UI.

2026-12-24 ~12:00 UTC, the grant request (Teams 26334's shared worker, SharepointShareService._inviteShareLink and its transport's invite):
- POST {siteUrl}{path} where path is:
  - /_api/v2.0/sites/root/items/{id}/driveItem/invite when the item's id and site are known;
  - else /_api/v2.0/shares/{encoded objectUrl}/driveItem/invite;
  - for a pasted or auto-provisioned share link, /_api/v2.0/shares/u!{base64(origin+path of the share URL)}/permission/invite.
- Body: {recipients, roles?, requireSignIn?}. recipients is [{objectId}] when objectId invites are on and the chat isn't federated, else [{email}].
- Headers: prefer "ReturnSpecificErrorCode" (+DeferRedeem for counts in a configured range, +getDefaultLink unless pre-redeem, +PartialSuccess), scenario "TeamsFiles" (or OneDrive's ShareFile scenario headers), Content-Type application/json.
- The recipients are cut to inviteApiUserPayloadLimit (prod 100) when enableInviteCallRecipientsLimitForAllPermissions is on, or the call limit checks are on for an org-scope link. An empty list after filtering is not sent.
- The answer's value[] has link.webUrl (or mainLink), id and failedRecipientResults[0].error.code (a partial success).
- The card (583258) passes enableHeadlessPermissionAuthority to the check component (nS.CN, not in the cached chunks). That component's own Give access handler is still to read; the worker's shareFiles is the only invite caller in the worker.
<!-- SECTION:NOTES:END -->
