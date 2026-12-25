// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// Image sources the QML remote-picture lint (qml_remote_image.mjs) accepts
// without the engine's checked fetch: each was traced to a value that is
// always local (a file Rust wrote into OST's cache, a file the user picked,
// a bundled asset, an image:// or data: URL) or that already comes from a
// checked call inside a helper. `id` is a hash of the binding, so editing
// one makes the lint ask for a fresh look (run
// `node desktop/tests/qml_remote_image.mjs` for the new id). TASK-0583.
const CACHE = "a file Rust downloaded into OST's cache (file://)";
const PICKED = "a file the user picked (FileDialog), or OST's own copy of it";
const THUMB = "a thumbnail Rust wrote into OST's cache (drive/files thumbnail, file://)";
const THEME = "a meeting theme's picture (TASK-0780): empty until backend.rs's preheat merges in the file:// path video_effects::theme_image "
  + "downloaded from AMS (https only, capped) into OST's cache, and empty if that failed";
export const REMOTE_IMAGE_ALLOW = [
  { file: "AdaptiveCard.qml", id: "a7005b4005", why: "a data:image/svg+xml OST builds from the icon's path data" }, // ic.svg
  { file: "AudioTestDialog.qml", id: "3aaa3fc468", why: "picture() returns bundled ../assets illustrations" }, // root.picture(...)
  { file: "Avatar.qml", id: "191bcd3b3c", why: "photo is backend.photoFor's cache file (people's photos, bot icons through the checked fetch)" }, // root.photo
  { file: "Avatar.qml", id: "cb05d074dd", why: "canvasPhoto is root.photo, a square avatar's cache file with .round.png swapped for the .jpg beside it (TASK-0853): the same local file's original" }, // root.canvasPhoto
  { file: "BannerImageDialog.qml", id: "5c048d0210", why: PICKED }, // dlg.source
  { file: "CalendarView.qml", id: "6eceb44ddd", why: "dashTile() returns a data:image/svg+xml OST builds" }, // root.dashTile(root.calDash, 2)
  { file: "CalendarView.qml", id: "63c0f08ed2", why: "dashTile() returns a data:image/svg+xml OST builds" }, // root.dashTile(root.calPrimary)
  { file: "CalendarView.qml", id: "986ebae146", why: "dashTile() returns a data:image/svg+xml OST builds" }, // root.dashTile(root.calDay)
  { file: "CallQualitySurvey.qml", id: "a20243d9a7", why: "noUrl/yesUrl are backend.emoticonUrl cache files" }, // modelData.rating === 1 ? root.noUrl : root.yesUrl
  { file: "CallWindow.qml", id: "dcdffe824b", why: "reactionUrl() goes through backend.cardImage" }, // win.reactionUrl(parent.modelData.n, false)
  { file: "CallsView.qml", id: "9f549341d1", why: "thumb_local: " + CACHE + "; only ever OST's own cache file: parsed empty, set solely by localize_recap (cached_image's file:// path), which load_call_recap runs as the chat recap card's path does" }, // recapPane.rec.thumb_local
  { file: "CaptchaDialog.qml", id: "ce15bb0a9c", why: "a data: URL Rust builds from the CAPTCHA challenge it fetched (join_checks::CaptchaChallenge::data_url)" }, // root.captcha.dataUrl
  { file: "CallWindow.qml", id: "fcd194a666", why: "a meeting app's icon from win.appPicture(), which returns backend.appPicture's cache file (the app icon fetched through the checked download)" }, // cell.modelData.iconSource (newGridItems: appPicture(t.icon))
  { file: "CallWindow.qml", id: "158f2845ca", why: "a meeting app's icon from win.appPicture(), which returns backend.appPicture's cache file (the app icon fetched through the checked download)" }, // ap.picture (set from win.appPicture(t.icon))
  { file: "CallWindow.qml", id: "b1e52f8d4e", why: "a meeting app's icon from win.appPicture(), which returns backend.appPicture's cache file (the app icon fetched through the checked download)" }, // bb.iconSource (bindAppTab: win.appPicture(tab.icon))
  { file: "ChannelPosts.qml", id: "ac40f9444b", why: "image_local: " + CACHE + ", or the outbox's local copy" }, // postHead.ann.image_local
  { file: "ChatSharedTab.qml", id: "4e6efeaa8e", why: "root.mainApi is backend (Conversation passes it, so the file names it qualified): backend.picture of the item's ams id" }, // root.mainApi.picture(tile.item.ams)
  { file: "ChatSharedTab.qml", id: "6f071d430a", why: "root.mainApi is backend (Conversation passes it, so the file names it qualified): backend.cardImage of the link's preview" }, // root.mainApi.cardImage(card.it.preview)
  { file: "ChatSharedTab.qml", id: "c222bb7881", why: "root.mainApi is backend (Conversation passes it, so the file names it qualified): backend.picture of a picture's ams id, else backend.cardImage of the link's preview" }, // row.it.kind === "media" ? root.mainApi.picture(row.it.ams) : ...cardImage
  { file: "CloudPicker.qml", id: "c8b8ef1e49", why: THUMB }, // tl.thumb
  { file: "CloudPicker.qml", id: "5f7a1a4537", why: THUMB }, // mt.thumb
  { file: "ComposeBox.qml", id: "17c1a7d509", why: "the cropped banner OST saved (grabToImage) from a picked file" }, // root.bannerImage
  { file: "ComposeBox.qml", id: "594d5a2148", why: THUMB }, // cc.modelData.thumbnail
  { file: "Conversation.qml", id: "85aebac42c", why: "local_path: " + CACHE }, // pic.modelData.local_path
  { file: "Conversation.qml", id: "610c170604", why: "preview_local: " + CACHE }, // fc.modelData.preview_local
  { file: "Conversation.qml", id: "708562901d", why: "iconSource is set from backend.cardImage" }, // chipItem.iconSource
  { file: "CustomEmojiAdd.qml", id: "307125544e", why: PICKED }, // root.picture
  { file: "DetailsPane.qml", id: "78113b7f2a", why: THUMB }, // root.info.thumbnail
  { file: "Emoticon.qml", id: "fbec8b430d", why: "Backends.core.emoticonUrl: the emoticon cache file" }, // { ... Backends.core.emoticonUrl(...) }
  { file: "EventsView.qml", id: "33d7ff3f09", why: "coverSource: the cropped file, or backend.cardImage" }, // branding.coverSource
  { file: "EventsView.qml", id: "9cbd4e0c21", why: "logoSource: the cropped file, or backend.cardImage" }, // branding.logoSource
  { file: "EventsView.qml", id: "fd681a9c50", why: "cropSource: a picked file, or coverSource/logoSource" }, // branding.cropSource
  { file: "FaceCaptureDialog.qml", id: "e52e50212c", why: "the frame OST captured, saved as a local file" }, // root.capturedSource
  { file: "FileActions.qml", id: "148ff5399d", why: "drive::location_picture's site logo, " + CACHE }, // locRow.pic.path
  { file: "FileActions.qml", id: "78c565f181", why: THUMB }, // pt.thumb
  { file: "FileCard.qml", id: "f62e000c0f", why: "callers pass backend.fileThumbnail (a cache file)" }, // root.thumbnail
  { file: "GroupPictureDialog.qml", id: "fbad9b0214", why: "dlg.app is backend (Conversation passes it, so the file names it qualified): backend.picture of the picked preset's URL" }, // dlg.app.picture(dlg.presetUrl(dlg.picked))
  { file: "GroupPictureDialog.qml", id: "c5221d0bde", why: "dlg.app is backend (Conversation passes it, so the file names it qualified): backend.picture of the picked picture's source" }, // dlg.app.picture(dlg.pickedSource())
  { file: "GroupPictureDialog.qml", id: "46ef5cd252", why: "dlg.app is backend (Conversation passes it, so the file names it qualified): backend.picture of a preset's URL" }, // dlg.app.picture(dlg.presetUrl(choice.modelData))
  { file: "ImageLightbox.qml", id: "acb1cb30e4", why: "local_path: " + CACHE }, // root.current.local_path
  { file: "LoopCard.qml", id: "74da698159", why: "the calendar card's page icon: root.be is backend (a typed alias), so backend.cardImage of the page's iconUrl, else a bundled ../assets icon" }, // root.be.cardImage(url) or ../assets/icons/*-loop-20.svg
  { file: "LoopChromeBar.qml", id: "78a28192ce", why: "loopGlyph(): a data:image/svg+xml from the bundled glyph list" }, // root.loopGlyph(...)
  { file: "LoopCommandingSurface.qml", id: "c34e593422", why: "iconSource(): a data:image/svg+xml from the bundled glyph list" }, // pop.iconSource(...)
  { file: "MeetingRecapsView.qml", id: "15b604a266", why: "recordingThumb: " + CACHE }, // preview.thumb
  { file: "MeetingRecapsView.qml", id: "8638e74708", why: "recordingThumb: " + CACHE }, // root.thumbs[...]
  { file: "OneDriveView.qml", id: "b255c97571", why: THUMB }, // fc.thumb
  { file: "OneDriveView.qml", id: "8a0fa23c77", why: THUMB }, // tile.thumb
  { file: "PersonalPhotosTab.qml", id: "b4c061570b", why: "personal_thumb: " + CACHE }, // root.thumbs[...]
  { file: "PostBody.qml", id: "01c778d730", why: "local_path: " + CACHE }, // picBox.p.local_path
  { file: "PreJoin.qml", id: "8aafdef421", why: THEME }, // win.themeBackground
  { file: "PreJoin.qml", id: "6aa2efdc73", why: THEME + "; else the bundled logo" }, // win.themeLogo || "../assets/logo.png"
  { file: "PreviewBody.qml", id: "801582dd03", why: "drive preview streamed to a local file" }, // root.preview.path
  { file: "ProfilePictureDialog.qml", id: "64437319bd", why: PICKED }, // root.chosen
  { file: "RecapCard.qml", id: "fd99f26f46", why: "thumb_local: " + CACHE }, // root.recs[0].thumb_local
  { file: "SearchSuggest.qml", id: "ee1ceb2e20", why: "Backends.core.cardImage (backend.cardImage) inside the block" }, // { ... Backends.core.cardImage(a...) }
  { file: "SearchSuggest.qml", id: "a12b2a5638", why: "it.src: " + CACHE }, // ic.it.src
  { file: "SearchView.qml", id: "8d1c823560", why: "Backends.core.cardImage inside the block" }, // { ... Backends.core.cardImage(a...) }
  { file: "SearchView.qml", id: "f4fef06fad", why: "imageOf(): image_url, " + CACHE }, // root.imageOf(...)
  { file: "SearchView.qml", id: "b0ca4b5391", why: THUMB }, // gcard.thumb
  { file: "ShareFileDialog.qml", id: "562c3ca134", why: THUMB }, // root.thumb
  { file: "TeamPictureDialog.qml", id: "a7db971546", why: PICKED }, // dlg.pending
  { file: "VideoClipCard.qml", id: "9e6cab780d", why: "thumb_local: " + CACHE + ", or the recorder's grabbed frame" }, // root.videoClip.thumb_local
  { file: "VideoClipRecorder.qml", id: "358a98277f", why: "the parent Image's source, which goes through backend.picture" }, // parent.source
  { file: "VideoClipRecorder.qml", id: "920517d9ed", why: "frames the recorder grabbed and saved locally" }, // shots[...]
  { file: "WebApp.qml", id: "a779f81b93", why: "the web view's icon (image://favicon/…)" }, // root.web.icon
];
