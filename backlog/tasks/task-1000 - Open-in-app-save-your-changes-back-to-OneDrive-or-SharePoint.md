---
id: TASK-1000
title: 'Open in app: save your changes back to OneDrive or SharePoint'
status: To Do
assignee: []
created_date: '2026-12-22T16:38:00Z'
labels:
  - compose
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Open in app edits a copy on this device: what is saved in the desktop app stays there. Teams on Windows opens the file in the desktop Office app, which saves back to the cloud. OST could offer the same for the desktop's apps: notice a copy saved since it was opened and offer to upload it as a new version of the file in Teams (keeping the other version when the file changed there meanwhile).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 After a copy opened from Teams is saved in its app, OST offers to save it back to its file in OneDrive or SharePoint
- [ ] #2 Saved back as a new version of that file; when the file changed in Teams since it was opened, OST asks which to keep and never overwrites the other silently
- [ ] #3 Nothing is uploaded without the person choosing it
<!-- AC:END -->
