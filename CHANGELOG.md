# Changelog

Notable changes to OST, newest first. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/). Releases up to 0.4.0 are
described on their [GitHub release pages](https://github.com/RandyNorthrup/ost/releases).
Changes not yet released are fragments in [changelog.d](changelog.d/README.md)
until a release assembles them here
(`python3 tools/ci/changelog.py preview` shows them).

## [Unreleased]

## [0.6.6] - 2026-12-25

A security and bug-fix release. The other side of a call can no longer
make OST use up memory with a stream of packets or messages. Mute and
"without audio" hold from the moment you choose them, also while your call
rings, while you join a meeting or while OST moves you into another
meeting, and a call without audio shows others' video and a shared screen.
A new meeting is booked at the time you picked when your computer and your
Outlook calendar are in different time zones. A sign-in renewal that never
answers no longer leaves OST without renewing until you restart it. On
Wayland, the sharing control bar no longer takes your typing as it
appears, and a new meeting keeps the options picked in its form. Everyone
on 0.6.5 or earlier should upgrade, especially if you mute while your
calls ring or use breakout rooms.

Known limit: if the connection's address changes in the same moment you
enter or leave a breakout room, the notice 'OST isn't getting updates
about this meeting' can stay on although updates arrive. The fix
announced for this release comes with the next one instead.

Known issue: if you edit a sent or scheduled message that contains a
picture placed there by another app, saving the edit can remove that
picture without a warning. Until this is fixed, edit such messages in
Teams. A fix is coming in the next release.

Known issue: OST doesn't show a picture that was stored without its usual
ID. If a message is nothing but that picture, the whole message is missing
from the chat in OST. A fix is coming in the next release.

Known issue: OST shows no banner and plays no sound for a message without
text, for example one that is only a picture, a GIF, a sticker or a video.
The chat still turns bold in the chat list. A fix is coming in the next
release.

Known issue: the AppImage and tarball carry Ubuntu 26.04's OpenSSL 3.5.5
for systems without OpenSSL 3 of their own. It's affected by
CVE-2026-95690 (low severity); Ubuntu has no fixed package yet. On systems
with their own OpenSSL 3, OST uses that one.

- **The other side of a call can no longer make OST use up memory.** In
  0.6.5 and earlier versions, OST kept some state for each stream and each
  message of a call without an upper bound. Once a call was accepted, its
  other side could make that state grow for as long as the call lasted,
  until OST became slow or the system stopped it. In a one-to-one call
  that is the other person; in a meeting it is Microsoft's media server,
  and whether another participant could do this through it is not
  established. Nothing could be read or changed this way, and nothing was
  reachable while a call was still ringing. The records kept per stream,
  the reports read from each control packet, the list of who may control a
  shared screen, the call's unfinished data messages and its data
  connections now each have a limit.
- **Mute and "without audio" now hold from the moment you choose them.**
  In 0.6.5, and probably in earlier versions, there were times when OST
  showed you muted, or in a call without audio, while your microphone
  was still being sent to the call:
  - **A call that was ringing.** If you muted while a call you made was
    still ringing, the call could start with your microphone on once it
    was answered.
  - **A move between meetings.** If you muted while OST was moving you
    into another meeting, for example into a breakout room or back to
    the main meeting, the mute could miss both the meeting you were
    leaving and the one you were going to.
  - **Other moments when a call starts.** From reading the code, the
    same could happen if you muted while you were joining a meeting, or
    if you muted in a breakout room and then went back to the main
    meeting. We fixed those too. Our automatic tests cover them; we
    haven't tried them on a live call.
  - **Without audio.** If you joined without audio, chose "Don't use
    audio" or had OST call your phone, the call's sound came back in
    both directions after a hold ended: when you came back from
    answering another call, came back from a breakout room, or resumed
    a meeting. That happened without you turning the audio on. Without
    audio, the video you receive, a shared screen and captions also
    stopped, as if the call were on hold.

  Now a mute made while your call rings, while you join a meeting, or
  while OST moves you into another meeting, holds from that moment:
  nothing more is sent, and the main meeting you come back to from a
  breakout room is muted if you muted there. A call without audio stays
  that way until you turn the audio on, and its video, shared screen and
  captions go on as usual (TASK-1131, TASK-1126).
- **A new meeting is booked at the time you picked, whatever the time zone
  of your Outlook calendar.** When your computer's time zone differed from
  the one set in your Outlook calendar, a new meeting you created in OST
  was off by the difference between the two (for example three hours late
  with the computer on New York time and the calendar on Pacific). In
  British Columbia and Alberta, whose clocks stay on summer time all year
  since 2026, meetings between early November and mid-March were an hour
  off while the calendar was still set to Pacific or Mountain time
  (TASK-1129).
- **A sign-in renewal that never answers no longer stops OST renewing.**
  After a network gap, a renewal in the background whose Microsoft page
  didn't load or didn't answer waited for ever and was never tried again,
  so OST stayed without renewing your sign-in until you restarted it. Now
  it ends after the failed load, or after 60 s without an answer, you stay
  signed in, and it is tried again at the next check, ten minutes later.
  After a refused sign-in the window no longer keeps loading: it says
  "Couldn't reach Microsoft to renew your sign-in. Trying again in a few
  minutes." The default log says when a renewal starts in the background
  and how it ended (TASK-1123, TASK-0838).
- **On Wayland, the sharing control bar no longer takes your typing as it
  appears.** On Hyprland (and for a moment on sway) the bar took the
  keyboard from the window you were typing in each time you started
  sharing, and kept it until you clicked elsewhere. The bar, the compact
  call window, the suggestion to move a call to another screen and the
  annotation window now appear without the keyboard; they take it when you
  point at them and click, or tap them, as before, and give it back as
  the pointer leaves them. On Hyprland and sway they still take the
  keyboard while the pointer moves over them (TASK-1085).
- **A new meeting keeps the options picked in its form, or says which it
  didn't.** The scheduling form's Options pane ("Who can bypass the
  lobby?" and "Record and transcribe automatically") did nothing: a new
  meeting always got the organization's defaults, without a word. Now each
  option you pick is set on the meeting once it's made. When one can't be
  set, a notice says the meeting was created and names the options to
  check in its Meeting options; it stays until you close it. The lists
  open at "Organization default", which leaves that option as your
  organization sets it, and a form without a Teams meeting offers no
  options (TASK-1091).

## [0.6.5] - 2026-12-24

A bug-fix release with a privacy fix: with a background or blur chosen,
the camera could send the real room until the effect was ready, and now
sends a covered picture until then. A draft taken from another device
keeps its quote, schedule, Important or Urgent mark and a channel post's
subject. Pictures pasted in a chat's own window or beside a recorded clip
arrive instead of going as empty pictures, and a message with files keeps
its pictures, emoji and quote. An app's card stays with the chat it was
picked in and goes only with its own message, and a channel reply that
can't go comes back to its box whole instead of being lost. Changing how
often a repeating meeting repeats keeps the rest of its rule. "OST isn't
getting updates about this meeting" no longer comes on when Teams' first
update arrives right after a reconnect. Everyone on 0.6.4 or earlier
should upgrade, especially if you use a background or blur, or send
pictures, clips or app cards.

Known issue (since 0.2.0): if your computer's time zone differs from the
time zone set in your Outlook calendar, a new meeting you create in OST
is booked at the wrong time, off by the difference between the two (for
example three hours late with the computer on New York time and the
calendar on Pacific). This includes British Columbia and Alberta, whose
clocks stay on summer time all year since 2026: if your calendar is
still set to Pacific or Mountain time, new meetings that take place
between early November and mid-March are off by one hour. Until this is
fixed, set both to the same time zone before you create a meeting. A
meeting that doesn't repeat can also be put right by opening it in OST
and setting its time again. Existing meetings are shown at the right
time.

Known issue (since 0.5.0): if you join a meeting with "Don't use audio"
or with phone audio, OST shows you no one else's video and no shared
screen. Until this is fixed, join with computer audio, then mute your
microphone and turn the speaker off in the call. Fixed in the next
release.

Known limit: if the connection's address changes in the same moment you
enter or leave a breakout room, the notice 'OST isn't getting updates
about this meeting' can stay on although updates arrive. Fixed in the
next release.

Known issue: the AppImage and tarball carry Ubuntu 26.04's OpenSSL 3.5.5
for systems without OpenSSL 3 of their own. It's affected by
CVE-2026-95690 (low severity); Ubuntu has no fixed package yet. On
systems with their own OpenSSL 3, OST uses that one.

- **With a background or blur chosen, the camera no longer sends the room
  before the effect is ready.**
  The effects sent the camera's picture as it was until they had a mask
  of you: the first frames after the camera started, and the whole call
  if the model never loaded or stopped. An old mask could also be used
  after blur was turned off and on, so the room showed where you used to
  sit. Now, until a fresh mask is ready, the whole picture is covered:
  your background picture alone, or blur over all of it, and Standout
  and Reporter send only their background. A background picture still
  loading is blurred, and a camera still sending while the avatar takes
  over is covered too (TASK-1084).

- **A draft changed on another device keeps your quote, schedule,
  Important or Urgent, and a channel post's subject.** Where drafts roam
  (Teams' roamed drafts), taking the other device's version of a chat's
  draft, by itself or with "Use this version", kept only its text: a
  scheduled message then went at once when you sent it, and a channel post
  without its subject and headline. A schedule whose time has passed
  meanwhile stays too, and Send says so, as for any draft (TASK-1034).

- **An app's card stays with the chat you picked it in.** A poll or
  another app's card put into the box stayed there when you opened
  another chat, and went out with your next message there. It now waits
  in its chat's box until you come back, as the box's files do, and an
  app's answer that arrives after you switched chats goes to the chat it
  was picked in (TASK-0956).

- **A picture pasted in a chat's own window arrives.** A pasted picture or
  captioned sticker sent from a chat popped out into its own window, or
  from a private chat in a call window, went as an empty picture: it was
  never uploaded. It now uploads first, as in the main window, and a
  message that can't go comes back to its window's box (TASK-1076).
- **A picture pasted beside a recorded clip arrives.** A pasted picture or
  captioned sticker sent with a video clip went as an empty picture. It
  now uploads first; if it can't, the message comes back to its box with
  its clip and a Loop component as its link, and a draft you write in
  that chat while it uploads is kept (TASK-1078). A card picked from an
  app can't come back with such a message; a notice now says to add it
  again.
- **A message with files keeps its pictures, emoji and quote.** Pictures,
  emoji, GIFs and stickers in a box with files were dropped from the
  message, and so was a quote with plain text. From a chat in its own
  window, files went with plain text only: formatting, @mentions,
  pictures and the quote were lost. They now go with the files, pasted
  pictures uploaded first; if a picture can't upload, the message comes
  back to its box with its files, a thread reply's too (TASK-1077).
- **An app's card sent on its own arrives.** A poll or another app's card
  sent with no text was never posted, and the box cleared. It now goes, as
  it already did in a reply (TASK-1073).
- **A link preview or app card goes only with its own message.** Beside
  files, the box showed a link's preview or card that the files message
  didn't carry, and a later message could take it, a quick reply even in
  another chat. The box no longer shows a link's preview or card beside
  files, an app's own card with files gets "An app's card can't go with
  files yet" at Send instead of being dropped, a reply's recorded clip
  takes an app's card with it, and whatever a message didn't take is
  cleared after it (TASK-1073).
- **A channel reply that can't go comes back to its box.** A reply with a
  pasted picture whose upload failed was lost, text, quote and clip with
  it, and one refused after its pictures uploaded (too large, its time
  passed) was gone with only a status line. It now comes back to its
  thread's box whole. A reply sent just before signing in to another
  account no longer goes out under that account (TASK-1080).
- **Changing how often a series repeats keeps the rest of its rule.** A
  repeating meeting made elsewhere that the form can't show exactly (the
  fourth Thursday of the month, or 12 times) was rewritten when you
  changed only its Repeat every, start or end: it became "every 2 months
  on day 24, no end". Now the series keeps its own rule and count and
  takes only what you changed; one OST can't send that way is refused,
  and nothing is sent. A new start's fourth weekday that is
  also the month's last goes as the Fourth, as Teams sends it (TASK-1065).
- **A series by date whose start moves takes the new start's day.**
  "Every month on day 24" with its start moved to the 26th repeats on
  day 26, as the form shows, and keeps its number of meetings (TASK-1065).
- **A scheduled channel post goes to all its channels.** A new post with
  "Post in other channels" could be scheduled, and at its time went to
  this channel alone. As in Teams, Schedule message is now hidden once
  other channels are picked (TASK-1079).
- **A reply with files for the channel too, or files with a Threads
  subject, are refused instead of cut short.** "Send to: thread and
  channel" with files sent them to the thread only, and a Threads
  channel's new message with a subject and files went without its
  subject. Send now says why and nothing goes; the box keeps it all
  (TASK-1079).
- **New chat keeps a recorded clip when someone external is picked.**
  Teams turns clips off in such chats; picking someone external or on
  Teams free dropped the clip at Send without a word. The box now says
  why, with Teams' own sentence, and keeps the clip to remove (TASK-1072).
- **A picture the box shows no longer goes missing without a word.** A
  message could go without a picture its box showed, without a word: if
  the picture's file was gone, or a picture had turned into plain text.
  Such a message now comes back to its box with why. A GIF placed by
  its web address, or a file whose path has "&", now goes with the
  message. A shared contact and pasted text with an invisible U+FFFC
  still send.
- **teams-cli keeps a multi-line message's line breaks.** A message sent
  from the terminal app (Ctrl+Enter's new lines included) showed in
  Teams as one run-on line; it now keeps its lines. So do the desktop's
  first messages in a new chat or group chat (TASK-1074).
- **Share this file goes to one chat or channel, as in Teams.** The
  dialog let you pick several chats, channels and people, but only the
  first chat got the file while the dialog closed as if all had it. Now
  a chat or channel is a pick of its own, people go together to their
  chat, and a mix is refused with a word (TASK-1070).
- **"OST isn't getting updates about this meeting" no longer comes on
  when Teams' first update arrives right after a reconnect.** If Teams'
  first update arrived right after a meeting's connection came back, OST
  could miss that it was a new one and show the notice for minutes
  although everything worked (TASK-0914).

## [0.6.4] - 2026-12-24

A bug-fix release. A message or channel post that can't be sent now comes
back to its box whole, with its text, files and a post's subject,
headline, banner and reply setting, instead of being lost. A message with
a picture or a clip keeps its code blocks, quotes and inline code, and a
scheduled announcement keeps its banner picture. A channel post with both
files and a subject, headline, banner or reply setting can't be sent yet;
OST now says so and keeps it, instead of sending it without them. A
scheduled message with files, or from a chat in its own window, no longer
goes out at once: OST says it can't schedule it yet and keeps it in the
box. A first sign-in no longer waits minutes when Teams asks for a short pause, and a
chat opened during such a pause loads by itself once it ends. If Teams on
the desktop keeps asking to change your video in a one-to-one call, OST
turns your camera off once before Teams would end the call, and says so. A
reply in Activity or Followed threads no longer takes over the previous
post's time or Important mark.

- **A message with files that can't be sent comes back to its box.** Its
  text, quote, Important or Urgent and files return to the box you wrote it
  in, or to that chat's draft; files already uploaded aren't uploaded again
  unless you changed them. When OST can't tell whether it went, it says to
  check the chat before you send it again (TASK-1014).
- **A message with a picture or a clip keeps its code blocks, quotes and
  inline code.** They went as plain lines and a white highlight
  (TASK-1020).
- **A channel post that comes back keeps its subject, headline, banner and
  reply setting**, and so does a post you leave unsent when you go to
  another chat, even before you've written its text. A post whose banner
  picture can't be uploaded comes back whole instead of being lost
  (TASK-1024).
- **A scheduled announcement keeps its banner picture.** It arrived with a
  plain colour banner (TASK-1025).
- **A channel post with files and a subject, headline, banner or reply
  setting isn't sent.** OST can't send those with files yet. Send says so,
  and the box keeps everything: remove the files or clear those fields
  (TASK-1024).
- **A scheduled message with files, or from a chat in its own window, no
  longer goes out at once.** OST can't schedule those yet, and it sent them
  straight away without a word, a reply in a thread with files too. Send
  now says so, and the box keeps everything: remove the files or the
  schedule, or send it from the main window. A chat in its own window no
  longer offers Schedule message, and its messages keep their Important or
  Urgent mark.
- **A chat opened while Teams asks OST to slow down now loads by itself**
  once Teams allows it again, often in the first minute after signing in.
  It stayed empty until you opened another chat (TASK-1029).
- **A first sign-in no longer makes OST wait minutes because Teams asked
  for a short pause.** While naming your group chats, OST counted each of
  several requests Teams turned away at once as a separate refusal, and
  then held every chat request for over two minutes. It now waits as long
  as Teams asks, stops naming chats during the pause, and names the rest a
  few seconds after it (TASK-1031).
- **A reply in Activity or Followed threads no longer takes over the
  previous post's time or Important mark.** Opening another post there
  kept the reply box's scheduled time and Important or Urgent, so the next
  reply could go at that time or flagged; in a channel's post view, a
  recorded clip stayed too. The box now starts empty for each post
  (TASK-1014).
- **If Teams on the desktop still keeps asking to change your video in a
  one-to-one call, OST turns your camera off before Teams would end the
  call, and says so.** Teams ends a call after 99 such changes. Near that
  point OST turns your camera off once, with a notice in the call window,
  and the call goes on. You can turn the camera on again; OST won't turn it
  off a second time in that call (TASK-1007).

## [0.6.3] - 2026-12-23

A bug-fix release. One-to-one video calls with Teams on the desktop no
longer end by themselves after a few minutes while your camera is on. OST
keeps each account's files on their own and clears them when you sign out.
Text you typed is no longer lost when a /chat message, Meet now's title, an
edit or a scheduled message can't be saved or sent. Files attached with a
recorded clip stay in the box, and a scheduled clip keeps its time. A
repeating meeting made on another of your calendars keeps its day and time.
The AppImage and tarball now start on systems that only have OpenSSL 4, and
the openSUSE .rpm uses OpenSSL 3 like every other package.

- **A one-to-one video call with Teams on the desktop no longer ends by
  itself after a few minutes.** With your camera on, Teams could ask OST to
  change the video more than 20 times a minute, and it ended the call at
  the 99th change, in our tests within two minutes at the earliest. OST now
  sends a one-to-one call's camera at 30 pictures a second, repeating the
  last one when the camera gives fewer, and answers such requests with a
  growing pause. In our tests with cameras giving 10 to 30 pictures a
  second, every call stayed up for as long as it ran; the longest, 29
  minutes, used 35 changes. The camera uses a little more of your upload:
  about 0.8 instead of 0.6 Mbit/s (TASK-1007).
- **Each account's files are kept on their own and cleared at sign-out.**
  Clip recordings, pasted and attached pictures, captioned stickers, banner
  pictures and custom emoji pictures, documents opened in their app,
  calendar attachments, report screenshots and Recognition photos are now
  kept in a folder of the profile's own, which only you can open:
  `~/.cache/ost/accounts/`. A message's recording and pictures are deleted
  once it has been sent (#896; advisory GHSA-2jp5-9f34-j65g).
  - Signing out also clears the shared picture caches for every profile on
    the computer, and the downloads list. The files you downloaded stay in
    Downloads.
  - The launcher's "Up next" meetings come out when you sign out. When you
    quit, only those already over come out.
  - The folders earlier versions shared, in `~/.cache/ost`, are cleaned up
    at start until they are gone. The stickers, banners and custom emoji
    pictures they made in `~/.cache/OST` go once they are a week old and no
    draft or unsent message uses them.
- **Changes you save to a document opened in its app are never lost.**
  - Opening it again doesn't write over your changes: the new copy goes
    beside it, as "Name (2).docx".
  - When you sign out, documents and calendar attachments you changed are
    moved to `Downloads/OST edited copies`. When OST next starts, a message
    tells you where.
  - If they can't be moved there (no Downloads folder, or a full or
    read-only disk), they are kept in a folder beside the account's,
    `~/.cache/ost/accounts/kept-…`. OST never deletes that folder. When OST
    next starts, a message tells you where.
  - Opening a file shows "You're editing a copy. Changes you save don't go
    to Teams."
  - **After the first start of 0.6.3**, every document and calendar
    attachment that an earlier version opened in its app is moved to
    `Downloads/OST edited copies`, changed or not: earlier versions kept no
    record of changes, so OST deletes none of them. They may be from any
    account that was used in OST on that computer login. Delete the ones you
    don't need.
- **A scheduled message Teams doesn't take comes back to its box.** When
  scheduling fails (offline, throttled, refused), the message returns to its
  chat's box as you wrote it: text, pictures, quote, Important or Urgent,
  and the time. If you've moved on, it goes to that chat's draft. The
  scheduled list is checked again, in case Teams took it after all. A
  channel post comes back without its subject, headline and banner
  picture, and with the usual reply setting.
  - A video clip comes back with it when its chat is open and the box holds
    no other clip. Otherwise its recording is moved to
    `Downloads/OST unsent clips`, or, without a Downloads folder, to a
    `kept-…` folder beside the account's. A message says where.
- **The log no longer holds file names, titles, search words or message
  text.** It records a length, a file type, a count or an id instead. Logs
  from earlier versions are deleted at the first start of 0.6.3. If you keep
  a copy of an older log, look through it before you share it.
- **A meeting whose updates stop reaching OST now says so.** OST learns who
  joins or leaves, who is muted and whether the meeting is being recorded
  from updates Teams pushes to it. When none has come 10 seconds after OST
  was let in, or when OST's push connection came back at a new address
  that the meeting doesn't know (its updates still go to the old one), the
  meeting window shows "OST isn't getting updates about this meeting, so it
  can't show whether it's being recorded", and a screen reader reads it
  once. It goes away by itself when an update arrives, never shows in 1:1
  calls or the lobby, and comes in addition to a recording notice already
  shown, never instead of it (TASK-0876).
- **Files attached together with a recorded clip are no longer lost.** A
  clip's message carries no files, yet Send cleared the box's attached
  files with it (0.6.2). They now stay in the box, shown as before, for
  the next message.
- **A scheduled message with a recorded clip waits for its time** when
  files are attached too. It was sent right away (0.6.2).
- **The AppImage and tarball start on systems without OpenSSL 3,** such as a
  fresh Fedora 45 or Ubuntu 26.10 (OpenSSL 4 by default). OST then uses its
  own copy of Ubuntu's OpenSSL 3, with the system's CA certificates, and
  says so in one line on stderr; everywhere else it keeps using the
  system's (TASK-0989).
- **The openSUSE .rpm now uses OpenSSL 3, like every other package.** From
  0.2.1 to 0.6.2 it was built against LibreSSL 4.4 instead: the spec asked
  for any package providing `pkgconfig(openssl)`, and on Tumbleweed zypper
  picked LibreSSL's. Calls, certificate checks and post-quantum key exchange
  worked with it. What it lacked: OST's log showed an empty list of offered
  key exchanges, `teams-cli tls-check` failed every host, and 1024-bit
  Diffie-Hellman was accepted. The .rpm now builds against OpenSSL 3.5, and
  every release checks which TLS library each package links (TASK-1006).
  After the update, the LibreSSL libraries (`libssl60`, `libcrypto57`) stay
  installed; OST no longer uses them. docs/security/cryptography.md has the
  details.
- **A /chat message or a Meet now title that can't be saved is no longer
  lost.** A /chat message that didn't go (refused, throttled, no network)
  was dropped without a word; it is now kept as an unsent message you're
  told about and can retry, as the profile card's quick message is. When
  Meet now's title isn't saved, a notice says the meeting started without
  it and shows the title you typed (TASK-1012).
- **A repeating meeting made on another of your calendars keeps its day and
  time.** OST sent its times in UTC, so a weekly meeting could repeat on
  the wrong weekday, and every occurrence moved by an hour when the clocks
  changed; an all-day event showed across two days. They now go in your
  time zone, and the repeat starts on the first meeting's date (TASK-1004).
- **An edit that can't be saved is no longer lost.** It is kept as that
  message's edit draft, with its text and formatting, delivery option,
  files and clip, exactly as you left it, and comes back when you open Edit
  again (TASK-1012).

## [0.6.2] - 2026-12-22

A security release. If you use the AppImage or the tarball, update: their
web engine gets a large set of security fixes. Every package
also stops leaving your unsent drafts behind when you sign out, and fixes
messages and clips that could reach the wrong chat, and a meeting link that
led to an empty meeting.

- **A newer web engine in the AppImage and tarball.** They now bundle
  OST's build of QtWebEngine 6.140.1, a security update of 6.140.0
  that brings 26 critical and about 90 high-severity fixes from Chromium
  (Chromium's security fixes up to 158.0.8127.89). The web engine shows Teams'
  sign-in, Loop, meeting notes, recordings and the other web pages inside
  OST.
  - The Flatpak takes its web engine from Flathub (`io.qt.qtwebengine.BaseApp`
    6.11: 6.11.3 plus the fixes Flathub backports), and this release doesn't
    change it. Google reports CVE-2026-125350 (XML) as exploited in the wild.
    The Flatpak doesn't have that fix yet; the AppImage has had it since
    0.6.1 (QtWebEngine 6.140.0). We recommend the AppImage until the Flatpak
    gets it ([proposed to Flathub](https://github.com/flathub/io.qt.qtwebengine.BaseApp/pull/413));
    on Fedora 45 and Ubuntu 26.10 it needs OpenSSL 3 first (below).
  - The .deb and .rpm use your distribution's QtWebEngine, which your
    distribution updates. On 2026-12-22: Fedora 45 has 6.140.1,
    Debian testing and openSUSE Tumbleweed 6.140.0, and Ubuntu 26.10
    6.11.2. Ubuntu 26.04's own (6.10.2, unchanged since February) doesn't
    have the CVE-2026-125350 fix either. On Ubuntu 26.04 we recommend the
    AppImage.
  - SECURITY.md's "Embedded web content" says how current each package's is.
- **Your unsent drafts no longer stay behind when you sign out.** A draft
  changed just before signing out could be saved again, and the next person
  to sign in to OST on the same computer login could see it in Drafts (#870,
  TASK-0978).
- **Fedora 45 and Ubuntu 26.10: take the .rpm or .deb.** Both systems
  moved to OpenSSL 4, and the AppImage and tarball need OpenSSL 3 (0.6.1's
  too). To use them there, first run `sudo dnf install openssl3-libs`
  (Fedora) or `sudo apt install libssl3t64` (Ubuntu 26.10). The AppImage
  and tarball now say this themselves when started without it, in a
  notification too when started from the desktop (#875).
- **Attached files, quotes and thread replies stay where you put them.**
  Attached files, a quote, the Urgent flag or a schedule could go along to
  the next chat you opened and be sent with its message, and a reply
  written in one thread could go to the next thread you opened. Each chat
  and thread now keeps its own, also when an upload finishes after you've
  moved on (#870, TASK-0978).
- **A recorded clip goes only to its own chat.** If you switched chats
  before a clip was stored, it could be sent into the chat you were now in,
  together with that chat's own unsent text. Each chat now keeps its own
  message, clip included, and it goes only there (#857, TASK-0953).
- **A New chat message goes only to the person you wrote to.** If their chat
  couldn't be opened (for example after the sign-in was lost), a message
  written in New chat to one person was sent into the chat that was open,
  with someone else. It now comes back in New chat to send again (#874,
  TASK-0954).
- **Share screen opens only in the call it started.** When a chat's Share
  screen couldn't start a call (for example, another call was ringing), the
  next call to connect, even with someone else, opened the share picker
  (#858, TASK-0955). Nothing was shared without a choice in the picker.
- **A message refused at Send stays in its box.** A message refused as too
  large, or scheduled for a time already past, used to clear the box and
  its draft. It now stays there, with its pictures, quote, options and
  schedule, and the reason is shown (#863).
- **Meet now: Start joins the meeting whose link you shared.** In Calendar ›
  Meet now, "Get a link to share" and then "Start meeting" made a second
  meeting, so people who opened the link waited in an empty one. Start now
  joins the meeting the link is for (#865, TASK-0976).

Known limitations:

- OST 0.6.x doesn't follow Teams' "hide attendee names" meeting setting;
  the next feature release does.
- An edit you haven't saved is lost when you switch chats; a fix is
  planned (TASK-0988).
- If you quit OST while a chat is open, its quote, Urgent flag and
  schedule aren't kept, only its text and pictures. After a restart, check
  them before you press Send.

### Security

- AppImage and tarball: QtWebEngine 6.140.1 (from 6.140.0),
  Chromium's security fixes up to 158.0.8127.89 (#871).
- Your unsent drafts no longer stay behind when you sign out: a draft
  changed just before signing out could be saved again, and the next person
  to sign in to OST on the same computer login could see it in Drafts. In
  0.5.0 to 0.6.1 (#870, TASK-0978; advisory GHSA-x626-p43c-rhw3).

### Fixed

- Chat: a recorded clip goes only to the chat it was recorded for, also
  when you switch chats before it's stored or several chats wait for
  theirs; the chat you move to is never sent to and its draft isn't touched.
  A waiting message belongs to the account that wrote it. In 0.6.0 and
  0.6.1 (#857, TASK-0953).
- Chat: a message written in New chat to one person is sent only once
  that person's chat is the open one; if it can't be opened, the message
  comes back in New chat to send again. Before, it was sent into the chat
  that was open, with someone else. In 0.6.0 and 0.6.1 (#874, TASK-0954).
- Calls: a chat's Share screen arms the share only when it actually places
  a call, and only for that call; before, a refused call left it armed for
  the next call to connect. In every release with Share screen in chats
  (#858, TASK-0955).
- Chat: a message refused at Send (too large, or scheduled in the past)
  stays in its box with its pictures, quote, options and schedule, and the
  reason is shown; one check decides for every send path, so the box no
  longer lets through what the send then refuses (#863).
- Chat: a compose box's quote, Urgent flag, schedule and attached files
  (local and cloud) stay with the chat they were set in, whichever way you
  open another chat (list, keyboard, notification, search); before, they
  went with the next chat's message, in every release up to 0.6.1. A cloud
  file still being read when you switch is filled in its own chat, not the
  open one (every release up to 0.6.1). A recorded clip, and its upload,
  stay with their chat too (0.6.0 and 0.6.1). A reply in a thread stays in
  that thread when you open another one in the pane; before, it showed in,
  and was posted to, the next thread (0.2.0 to 0.6.1). A message whose
  pictures failed to upload keeps its quote, Urgent flag and schedule in its
  chat's draft, also after a chat switch or a restart; before, Send then
  sent it at once (0.6.1) (#870, TASK-0978).
- Calendar: Meet now's Start meeting, after Get a link to share, joins the
  meeting the link is for instead of making a second one; a reopened panel
  starts afresh, and the buttons wait for an answer (#865, TASK-0976).

### Changed

- CI: apt's packages are fetched in parallel before each install, so one
  slow mirror connection no longer stalls a build (#866).

## [0.6.1] - 2026-12-22

A security and hotfix release. If you use 0.6.0, update: several actions
could send a call or a message to the wrong person or chat, and the
AppImage's web engine was missing fixes for flaws already exploited.

- **Calls go to the person you chose.** Call back, Call on a person and a
  profile card's Call now call that person in their chat, also when it's
  already open. Before, no call was placed then, and the next chat you
  opened, with anyone, got the call (#848, TASK-0946).
- **A quick message goes only to that person.** A profile or hover card's
  quick message now goes only to that person. Before, if their chat couldn't
  be opened or opened slowly, it was sent into the next chat you opened
  (#848, TASK-0951).
- **A new chat's first message goes to the people you wrote to.** If making
  a new chat failed, its first message used to wait and go into the next new
  chat made, with someone else; it now comes back in New chat to send again
  (#849, TASK-0952).
- **A meeting reply stays in the meeting.** In a call, the chat bubble now
  opens the meeting's chat. Before, it showed whatever chat the main window
  had open, so a reply meant for the meeting went to that chat (TASK-0781).
- **Another account no longer sends your queued messages.** If your session
  ended and a different account signed in on the same profile, messages you
  had queued could be sent, and your drafts shown, under that account.
  They're now removed when a different account signs in, as signing out
  does (#850, TASK-0967).
- **A pasted picture's message stays in its chat.** A message with pasted
  pictures now goes to the chat it was sent in. Before, if you opened
  another chat while its pictures uploaded, it went to whichever chat was
  open when the upload ended, and a scheduled one went at once (#851,
  TASK-0964). A notification's quick reply also goes as its text alone,
  without a link card, quote, Urgent flag or schedule meant for another chat
  (#851, TASK-0965, TASK-0966).
- **A newer web engine in the AppImage, tarball and AUR `ost-bin`.** They now
  bundle Qt 6.12.1 and OST's build of QtWebEngine 6.140.0, which takes in
  Chromium's security fixes up to 157.0.8103.50, a range in which Google
  reported eight flaws as already exploited: CVE-2026-2441 (CSS),
  CVE-2026-3909 (Skia), CVE-2026-3910 (V8), CVE-2026-5281 (Dawn),
  CVE-2026-11645 (V8), CVE-2026-85046 (V8), CVE-2026-87491 (V8) and
  CVE-2026-125350 (XML). 0.6.0 bundled Ubuntu's QtWebEngine 6.10.2, with
  fixes up to 144.0.7559.96. Their QtWebEngine also plays H.264 and AAC now.
  - The Flatpak keeps Flathub's QtWebEngine for its KDE runtime (Chromium's
    fixes up to 155.0.8059.85, plus the ones Flathub backports). It doesn't
    have the fix for CVE-2026-125350 yet; it's
    [proposed to Flathub](https://github.com/flathub/io.qt.qtwebengine.BaseApp/pull/413),
    and the Flatpak is rebuilt when Flathub publishes it. Use the AppImage
    meanwhile.
  - The .deb, .rpm and AUR `ost` use your distribution's QtWebEngine, which
    your distribution updates.
  - SECURITY.md's "Embedded web content" says how current each package's is.
- **No crash at start with `QT_PLUGIN_PATH` set.** The AppImage, tarball and
  `ost-bin` no longer let variables such as `QT_PLUGIN_PATH` point their
  bundled Qt at your distribution's Qt, which crashed them at start on
  Wayland; programs OST opens, and OST itself after Save and restart, still
  get your values (#856).
- **Fewer secrets in debug logs.** A push connection's signed connection
  parameters and a socket.io session id are taken out of every log line
  (TASK-0937).

Known limitations:

- OST 0.6.x doesn't follow Teams' "hide attendee names" meeting setting;
  the next feature release does.
- If you record a clip as the first message of a new chat and open another
  chat before the clip has finished processing and uploading, the clip is
  sent to the chat that's open when it finishes, together with that chat's
  own unsent text; the new chat's text stays there as a draft. Stay in the
  new chat until the clip is sent. A fix is planned for 0.6.2.

### Fixed

- Calls: Call back (on a toast, a missed call or Activity), Call on a person
  and a profile card's Call now call that person in their chat, also when
  it's already open. Before, no call was placed then, and the next chat you
  opened, with anyone, got the call. A call whose chat couldn't be opened, or
  opened slowly, could also ring someone else. A call that can't be placed
  now says so. In every release from 0.1.0 to 0.6.0 (#848, TASK-0946).
- Chat: a profile or hover card's quick message now goes only to that
  person, whatever chat is open or opens next. Before, when their chat wasn't
  the open one and couldn't be opened, or opened slowly, the message was sent
  into the next chat you opened, to someone else. A quick message that
  doesn't send now stays in their card, marked "Failed to send.", with Retry
  and Delete, on work and personal accounts; before, its text was cleared
  with no error. A quick message to yourself goes to your notes; before, if
  your notes weren't open, it went into a chat with yourself that isn't
  your notes, so it didn't reach them. In every release from 0.1.0 to 0.6.0
  (#848, TASK-0951).
- Chat: a new chat's first message, with its files, now goes only
  into the chat made for the people you wrote it to. Before, if making that
  chat failed, the message was kept and sent into the next new chat made,
  with someone else; two new chats asked for at once could swap messages. A
  chat that's refused or fails now gives the message back in New chat, to
  send again. In v0.6.0 and earlier (#849, TASK-0952).
- Meetings: in a call, the chat bubble opens the meeting's chat, not
  whatever chat the main window shows, so a reply goes to the meeting
  (TASK-0781).
- Sending: a message with pasted pictures goes to the chat it was sent in,
  with its quote, delivery option and schedule, though another chat is
  opened while its pictures upload; it used to go to the chat open when the
  upload ended, and a scheduled one went at once. If its pictures can't
  upload, it goes back to that chat's message box (or its draft) as it was,
  with its quote, Urgent flag and schedule, instead of being lost; a Loop
  component in it comes back as the component's link, after the text, and
  the status says "Couldn't send the picture. Your Loop component is in the
  message as a link." (the same sharing link, so the same people can open
  it; the live component returns in a later release). Text typed in that
  chat after Send stays its draft: a message that finishes sending no
  longer clears it (#851, TASK-0964).
- Sending: a quick reply from a notification banner, and a post from a
  channel window, no longer carry the link preview or app card of a link
  last sent in the main window's compose box (#851, TASK-0965).
- Sending: a quick reply from a notification banner goes as its text alone;
  it used to take the quote, Urgent or Important flag, schedule or Loop
  component set in the compose box for another chat. A message with files
  takes its own quote and delivery option instead of leaving them for the
  next message (#851, TASK-0966).
- Accounts: after a session ended and another account signed in on the
  same profile, the first account's queued or failed messages could be sent,
  and its drafts kept, under the new account. They're now removed when a
  different account signs in, as signing out does, while the same account
  signing in again keeps and sends them (#850, TASK-0967).
- AppImage, tarball and AUR `ost-bin`: they start with `QT_PLUGIN_PATH` and
  the like pointing at the distribution's Qt; the bundled Qt 6.12 loaded the
  system's plugins and crashed (on Wayland) before. Programs OST starts, and
  OST itself after Save and restart or Sign out, get the user's values back
  (#856).

### Security

- AppImage, tarball and AUR `ost-bin`: Qt 6.12.1 and QtWebEngine 6.140.0
  (Chromium's security fixes up to 157.0.8103.50, a range with eight flaws
  Google reported as exploited), from Qt's own release and OST's QtWebEngine
  build, in place of Ubuntu's Qt 6.10.2 and QtWebEngine (144.0.7559.96)
  (TASK-0654, TASK-0795). The Flatpak doesn't have the CVE-2026-125350 fix
  yet (see above).
- Logs: a Trouter socket's signed connection parameters (`sr` with
  `sig`, `connectparams`, `reconnectUrl`) and a socket.io socket's session
  id in its address are taken out of every log line, as the Skype token
  already is; the debug log of the push connection used to keep `sr`
  (TASK-0937).

## [0.6.0] - 2026-12-15

The first release after 0.5.0: 274 pull requests. The ones users notice first:

- **Sign in with a passkey from your browser or password manager.** OST's
  security-key dialog on Microsoft's sign-in page now offers "Use a passkey
  from your browser or password manager": it switches to Teams desktop's
  device-code sign-in, so you finish in your own browser, where that passkey
  works, and OST carries on (#559, issue #402). Security keys work in the
  embedded sign-in itself too (#447).
- **Calls through Teams' relays.** STUN and TURN go to Teams' own relays,
  every call offers a relay candidate, and media goes through the relay when
  that's the path that works, so calls connect behind carrier-grade and other
  restrictive NATs. OST no longer contacts Google's STUN server (#581). Calls
  behind a port-mapping NAT name the right port in their offer (#403, by
  th3noname, who also first got calls through Teams' UDP relay in #395).
- **Cancelling a meeting works on every account.** Some mailboxes, never
  opened in Outlook on the web, answered every calendar action with an empty
  reply; OST now starts Outlook's session first, as Teams' hosted calendar
  does, so Cancel meeting and the event page work there too (#597).
- **Every package proves it can show a web page before it ships.**
  `ost-desktop --check-web` loads a page in Qt WebEngine, and every package
  build runs it. It caught a development-build regression (never released)
  in which the AppImage, the tarball and AUR `ost-bin` lacked Qt WebEngine's
  helper process and stopped at their first web page (#546).

Thanks to **pbjorklund** (the plan sandbox seeds Rust's hash keys before it
locks down, #492, and the card link report, issue #611), **th3noname**
(#403, #395) and **Serph91P** (the minimized meeting window in the dark
theme, #289).

### Added

- `ost-desktop --check-web` shows a local page in Qt WebEngine, runs script
  in it and exits 0 when that works: a quick check that a package's web
  engine (its helper process, resources and locales) is complete. Every
  package build runs it (TASK-0794).

- Calls: with a second call taken and the first on hold, Merge Calls brings
  the held person into the call ("Choose a call to merge", as Teams
  desktop), which becomes a group call (TASK-0631).

- Calls: Transfer and Consult open Teams' Transfer the call and Consult then
  transfer the call dialogs: suggestions, the person's chip, Transfer to an
  audio call or to their work voicemail, a call topic for the recipient
  (48 characters), Ring back when your organization allows it, and Start a
  call / Open chat for a consult; while a transfer goes through the call
  reads "Transferring to …" with the bar's controls disabled, and a
  refused one comes back held with "Couldn't reach …" (TASK-0622).

- Calls: an incoming call's notification says why it reached you, as Teams
  does: Forwarded by, Call for (a delegator or a call queue), Transferred
  by, On behalf of, with that person's picture; a private line's, a group's
  and a call topic's second line; and forwarded or delegated calls ring
  with the ringtone chosen for them. Ctrl+Shift+J joins from a Meeting
  started notification and Ctrl+Shift+R opens its chat (TASK-0606).
- Calls: History now comes from Teams' call history service, as many calls
  as your organization allows (up to 3,000), and a missed call with a
  voicemail is one entry with a voicemail icon; the Voicemail filter lists
  them (TASK-0606, TASK-0630).
- Calls: when the connection goes during a call, the call says "Hold on"
  and waits up to 90 seconds for it; if it doesn't come back, the call
  window says it dropped and offers Call back or Rejoin. A call you hang up
  within seconds of connecting asks why, as Teams does (for those who turned
  the call quality survey on). A queue's call someone else answered says
  who (TASK-0628).
- Quality: CI runs the QML unit tests (`desktop/tests/tst_*.qml`, Qt's
  qmltestrunner, offscreen) on every pull request, and fails when one fails
  or when there are none; the first tests the lists' keyboard
  (docs/testing/qml-tests.md, TASK-0771).

- Quality: every source file of OST's own starts with its copyright and
  licence (`SPDX-FileCopyrightText: Copyright the OST contributors`,
  `SPDX-License-Identifier: MIT`), checked in CI; `vendor/` keeps its
  upstream notices (TASK-0648).
- Quality: CI starts the app as users run it (its runtime Qt plugins and
  QML modules installed) and fails on any Qt or QML warning at start-up
  that main doesn't have, so a component that won't load or an import cycle
  that stops Main.qml can't merge (#590).

- Sign-in: security keys (WebAuthn) in the embedded sign-in (#447), and a
  passkey from your browser or password manager through device-code
  sign-in, with the code, Open browser and the reason it stopped when it
  does (#559).
- Calls: Teams' relays for STUN and TURN (UDP, TCP and TLS 443), relay
  candidates in every offer and answer, and media through the relay (#581).
- Calls: group chat audio drop-in with its live roster and Ring others to
  join (#399); call keys that work from anywhere on the desktop, Ctrl+Shift+P
  and the shared screen's zoom keys (#334); zoom and pan of a shared screen
  with the presenter's name tag (#344); the sharer's border around a shared
  screen or window (#379, #390); presenting minimizes into the compact
  gallery (#372); the Calls app's Teams Phone line and delegator tabs (#465);
  History's Copilot area and a recorded call's recording card (#487).
- Meetings: the stage as Teams lays it out (speaker swap, bars, gallery
  limit, reactions, raise hand, View menu; #341); the People pane and
  pre-join as Teams builds them, with its join checks (CAPTCHA, pre-meeting
  consent; #352, #387, #471, #513); the Apps pane, meeting app side panels
  and app tabs (#345); organization backgrounds and the video effects policy
  (#410); the spoken-language prompt and others' network strength (#377);
  Notes and a floating window choice as Teams (#336); Meet now's landing
  (#460).
- Calendar: live sync, your week, category colours, the new peek card and
  the grid's mouse and keyboard (#349); the work plan, People in office and
  your work location from the after-hours line (#370, #442).
- Chat: the keyboard as Teams in the chat list and messages (#331); chat
  list filters, menus, sections, dragging and section icons (#333, #369,
  #421, #422); a chat's Shared tab from Teams' service (#342); message
  action details (#362); the conversation header's details (#359); Show
  hidden chat history where Teams shows it (#468).
- Activity and notifications: banners per activity type, desktop Do not
  disturb and the jump list (#351); your own presence as Teams pushes it,
  with priority contacts (#340, #378). An unread urgent message notifies
  again every 2 minutes for 20 minutes, as Teams does (#610).
- Files and apps: Create or upload, drag-and-drop uploads with progress and
  a channel's ··· commands (#335); Store requests for blocked apps,
  private channels' apps and tags (#348); channel tags on private and shared
  channels (#398); Teams' app caching for hosted apps (#297).
- OST Sans, a renamed Selawik whose Semibold advances match Segoe UI (OFL;
  #446).

### Changed

- Calls: ending a call closes its window at once, as Teams does, instead of
  showing "Call ended" for two seconds (TASK-0628).
- Calls: holding and resuming a call is announced to screen readers;
  Transfer and Consult hold the call first and leave it held on Cancel; the
  dial pad is always usable (TASK-0622).
- Calls: Speed dial is kept in your account (your contacts' speed dial tag),
  so Teams and OST show the same list (TASK-0630).
- Calls: a group chat's call asks "Are you sure you want to call everyone
  in the group?" first when the chat has more than two people, and a call
  waiting over your call beeps every 5 seconds instead of ringing, as
  Teams does (TASK-0606).
- Calls: the dial box takes several people, as chips; Call rings them all
  in your group chat with exactly them (a new one when there's none), as
  Teams does (TASK-0630).

- Memory: OST holds far less while it sits idle. What isn't on screen is
  made the first time it's opened instead of at start: OneDrive, search
  results, Calls, Meet, Your teams, the create and join team pages, the
  meeting form and the personal event page in Calendar, the call and
  pre-join windows (no longer made ahead of a call), closed dialogs such
  as the profile card, app details and keyboard shortcuts, the Move to and
  Copy to picker, and the rows of closed menus, dropdown lists and hidden
  lists. Icons are drawn at the screen's own pixel size for the zoom
  instead of always twice it. The objects OST keeps at idle went from
  about 55,000 to 18,000 (TASK-0492), and the memory a message arriving
  while nobody uses OST leaves behind is given back (#627).

- Start-up and views: the app's JavaScript modules are compiled ahead of
  time (#507), QML is compiled only when it changed and in parallel (#311),
  QML loads without Qt's file selector (#393), and the theme's helpers are
  typed so compiled bindings call them directly (#570). The QML disk cache
  is keyed by the build's own QML, so a new version never runs an older
  one's cached code (#488).
- Look and feel, matched to Teams desktop 26304/26334: the call bar's states,
  Mic and Camera and its timer (#330, #385, #462, #535); the meeting tiles,
  hand badge and stage in dark meetings (#312, #315); the compose box,
  formatting bar, fun picker, hover bar and message spacing (#428, #436,
  #440, #443, #544); chat header tabs and the quoted reply card (#439,
  #467); the chat list's rows, unread names and dots (#481–#485, #531);
  Settings' texts, values and left pane (#426, #429); the live captions
  pane (#453); the in-call No Microphone notice (#463); primary buttons'
  pressed fill (#548, #567); Copy link's sheet (#319, #328); shared and
  archived channels' icons (#532); the chat list's tree spacing (#515).

### Fixed

- Calls: incoming call and meeting audio no longer crackles, stalls and
  then sounds sped up on uneven networks such as Wi-Fi (issue #284). OST
  now keeps an adaptive playout buffer, as Teams does: it starts with a
  small cushion that grows when frames come late and shrinks again, fades
  instead of cutting when audio runs out, and corrects extra delay or clock
  drift by playing at most 1 % faster or slower (or by skipping silence)
  instead of dropping 20 ms pieces of speech. Lost packets are concealed
  with Opus' in-band FEC and loss concealment instead of being left out
  (TASK-0587).

- Calls: CSA calls use the profile's CSA region (#454, issue #400); a call
  placed before the push channel connects waits for it instead of failing
  (#576); two calls with the same person stay apart (#382, #511); the
  original call ends after a transfer or park completes (#464); a call that
  only rang here makes no call window (#580).
- Chat: unread chats from every slice of conversations, not only the
  latest hundred (#448); read receipts load again after signing in (#430);
  meeting chats stay in the chat list after opening them from search
  (#292); a /meet/ short link joins its own meeting, not a new one (#332);
  joining a team with a code opens the team (#547); a chat keeps its "Last
  read" line when another device reads it meanwhile, as Teams does (#609);
  card links with brackets in their text, backslash escapes and Adaptive
  Card columns show as Teams shows them (#617, issue #611); a legacy
  team's Hide all channels, Leave and Hide reach the service (#619, issue
  #614).
- Calendar and calls: a meeting you schedule shows in the calendar at once
  (#490); a 1:1 call placed by id alone shows the person's name, not "?"
  (#631); installed from the .deb, OST's camera works with KDE's camera
  portal, as OST now names itself to xdg-desktop-portal at start-up (#629).
- A refused rich-text picture no longer crashes OST (#346); the background
  catalog loads when Teams' CDN sends it gzip-encoded (#383); notification
  banners show folded replies and reactions again and open on the primary
  monitor (#456); High contrast fixes across search, read receipts, tiles,
  the call bar, the chat list and every dialog's overlay (#424, #438, #452,
  #458, #484, #582).
- The minimized meeting window follows the dark theme (#289, by Serph91P).
- install-user.sh's menu entry starts the installed binary by its full path
  outside /usr (#293).

- Start-up prints no QML warnings of OST's own any more: the Calls app's
  speed dial no longer re-runs its binding in a loop, and the sign-in page
  no longer binds to a property Qt can't notify about (#636).

### Security

- The plan sandbox seeds Rust's hash keys before it locks down, so plans
  that build hash maps no longer fail under it (#492, by pbjorklund).
- QML can only fetch from an allowlist, and rich text shows only OST's
  cached pictures (#291); the Q25 hardening and correctness passes over the
  engine, calling, QML and C++ (#295, #296, #298, #299, #302).
- Release tags must be signed by a key in `.github/release-tag-signers`, and
  every fuzz target runs on the release commit before anything is published
  (#326). CodeQL runs as a workflow of the repository's own (#434). Each
  release carries an OpenVEX document for the bundled libraries (#360).
- The AppImage bundles a minimal, current FFmpeg (8.1.4) (#375).
- The OST Sans build uses fontTools 4.60.2 (GHSA-768j-98cg-p3fv; build tool
  only, #561).
- Every source file carries its copyright and SPDX licence lines, checked
  in CI (#529).

## [0.5.0] - 2026-12-07

### Added

- Admin policy: administrators can lock settings and turn features off for
  every user of a machine with `/etc/ost/policy.json` (the Flatpak reads it
  from its policy extension): the update check, Better Together, Teams
  Rooms proximity, apps by ID, Copilot and AI features, optional connected
  experiences, the log level, Extended diagnostics, feedback and diagnostic
  data, where files and links open, the download folder, auto-start,
  cameras and microphones by name, and which accounts may sign in
  (personal accounts, tenants). Locked settings show "Managed by your
  organization" with a lock; `ost-desktop --print-policy` shows the policy
  in force. See docs/security/hardening.md, "Admin policy" (TASK-0501).
- Calls: a call's People pane dials numbers, as Teams does. When you may
  call phone numbers, "Invite someone or dial a number" lists the number
  your typing reads as first (letters become their keypad digits and your
  dial plan applies), with the External badge; picking it rings that
  number into the call, and a 1:1 call becomes a group call (TASK-0347).
- Chat: a picked bot's command menu ends with Settings for a bot that has
  a configuration, as in Teams; picking it opens the bot's configuration
  page (TASK-0436).
- Calls: call waiting, as in Teams. A second call rings with Teams' call
  toast while you're in a call. Accept puts the first call on hold and
  turns the window to the second; Decline ends only the second call. When
  the second call ends, the window goes back to the first, still on hold
  (TASK-0502).
- Calls: Give control and Request control in 1:1 calls with Teams desktop,
  both ways, as in meetings. A share after a hold reaches the other side,
  and a hold ends your share, as Teams desktop's hold ends its own
  (TASK-0503, TASK-0504, TASK-0538). Remote control was checked live
  against Teams desktop on Windows 11, with OST controlling and being
  controlled; docs/qa/remote-control-certification.md has the results
  (TASK-0469).
- Meetings: Teams' recording notice ("Started by …") and its explicit
  recording consent. When a meeting's policy asks everyone to agree, your
  microphone, camera and Share wait for your Yes, and starting a recording
  first asks "First we'll need everyone to agree", as in Teams (TASK-0513).
- Releases attach the complete source of the libraries the AppImage, the
  tarball and AUR `ost-bin` bundle, as
  `ost-<version>-bundled-libraries-source.tar`: Ubuntu's source packages
  at the exact versions in BUNDLED-LIBRARIES.md. It replaces the written
  offer (TASK-0453).
- A benchmark suite against Teams desktop and Teams web
  (docs/perf/benchmarks.md, tools/perf), with a CI guard against large
  start-up regressions (TASK-0476). The 0.5.0 scoreboard is under
  Changed.
- Quality: OST has the OpenSSF Best Practices passing badge (TASK-0517).
  CI lints every language (QML, C++, JavaScript, shell and Python as well
  as Rust; TASK-0526), and the unit tests cover 87.92% of the Rust lines
  that can run in CI, with a local HTTPS test server for network code
  (TASK-0529 to TASK-0537).

### Security

- Releases (TASK-0585): the release job reads a package's payload only in
  the format RPM uses, so another archive format can't slip links past
  its check.
- Releases (TASK-0584): the release job unpacks a package only when its
  files are all plain files and folders inside its own tree.
- The pre-0.5.0 security re-audit (TASK-0567): an AI-assisted code review,
  checked by hand, in docs/security/audit-2026-12-05.md, linked from the
  assurance case; SECURITY.md, PRIVACY.md and hardening.md corrected where
  they no longer matched the code.
- Meetings (TASK-0582): Meeting info, the meeting form and Events' email
  templates show what the sanitizer leaves after OST's own adjustments,
  never text turned into markup; quotes in text are kept as text, and a
  message's cached pictures replace only the picture's own address.
- Meetings (TASK-0581): a file link in an event's body shows only its
  own icon, and only a picture kept inside the body; OST reads every
  HTML attribute by its whole name, so a `data-` marker never stands in
  for a link or picture address. Cached pictures and GIFs are readable by
  you only. The release job refuses a package file outside its own tree.
- Pictures and permissions (TASK-0580): a Loop component's icon is fetched
  by OST like a card's picture; inline message pictures are size capped
  and shown only as raster pictures; every web permission request is asked
  again, so turning an app's permission off takes effect.
- Chat (TASK-0577): a GIF, sticker or store icon loads only from the host
  OST checked, as it read it; an address written to mean another host to
  the picture loader isn't loaded.
- Releases (TASK-0579): the release signing key is kept in a protected
  `release` environment that only `v*` tag runs may use (as any future
  AUR deploy key will be); dry runs from a branch use no environment and
  never get it.
- Hardening, third batch of low findings (TASK-0578): a status note's
  mentions are escaped; app review pages, Loop component permissions and
  audio recap transcripts check their address before a token goes with
  it; the single-instance socket is owner-only in an owner-only runtime
  folder; saved backgrounds and the command line's caches are
  owner-only; frame sizes are worked out without wrapping; an app card
  that doesn't name its app isn't refreshed by itself while a policy
  limits apps; personal-chat video posters come only through OneDrive or
  SharePoint links and are size capped; video backgrounds and clip music
  download over https only with size caps.
- Meetings (TASK-0576): a presenter's background picture in presenter
  mode loads only from Teams' own static content, over https. An agent's
  meeting text, a file's version in Details, and words and links the
  compose box inserts are escaped.
- Plain text where it belongs (TASK-0573): calendar event details,
  OneDrive, channel files and People rows, and other wrapped labels show
  what others wrote as plain text, so markup in an event's place or preview
  can't load pictures; the QML text-format lint now covers wrapped labels.
  Mention links a bot's compose action or a quick reply builds are escaped.
- Web page hardening (TASK-0572): hosted apps' frames reached through
  `window[n]`, `frames[n]` or `window.open` are camera-gated like the
  others, and an app's Media permission opens the camera only in frames on
  the app's own domains; a page's own print request follows the same rules
  as OST's print hook; dialogs (task modules) load only from the app's
  valid domains, as Teams requires; the OneDrive Copilot pane's frames load
  only https, blank or blob: pages; custom emoji ids are checked before
  they reach an address; the video filter, Avatars and Cameo sockets take
  one connection, from OST's own page only, and the filter page keeps the
  socket's address out of its globals.
- Flatpak (TASK-0572): the PipeWire socket is shared read-only, and the
  manifest says what each system service grant allows (Flatpak grants a
  whole service) and what OST uses it for. `fluid-loader.js` has a
  provenance record (sources, toolchain, SHA-256) that CI checks.
- Release (TASK-0572): each release attaches its tagged source as
  `ost-<version>-source.tar.gz`, listed in SHA256SUMS and attested, and the
  AUR `ost` package builds from it; the AUR update refuses any source that
  isn't a release file and checks that SHA256SUMS was attested by
  release.yml for that tag. The bundled libraries' source for a version
  the Ubuntu archive has replaced now comes through apt from
  snapshot.ubuntu.com, checked against the archive's signed indexes,
  instead of unchecked from Launchpad. The release key's signing container
  is pinned by digest. The release job's license check unpacks the
  AppImage with unsquashfs instead of running it, and the hourly run
  pruning tells a pull request's runs by their event and repository before
  their branch name.
- App host hardening (TASK-0563): the meeting stage frames shared
  whiteboards, annotations and Excel Live only from those services' own
  hosts; the teams you're in and a chat's members go only to an app's own
  pages; and only apps Teams offers deeply nested sign-in to may add
  trusted origins for it.
- Open in desktop app (TASK-0564) checks the type of the file it actually
  downloads, not the name the message showed, before handing it to the
  desktop's app.
- Calls (TASK-0570): a call you're transferred to, or a call that
  replaces yours, keeps your mute; the microphone no longer comes on while
  the window shows Muted.
- Release verification (TASK-0562): `tools/verify-release.sh` checks every
  file in the folder, or the files you name, and fails on a file
  `SHA512SUMS` doesn't list, naming each file it verified. Only tagged
  releases are signed with the ML-DSA-87 release key (dry runs never get
  it), release builds restore no CI caches, and the AUR key is only in the
  step that pushes. `install-hfp-calls.sh` writes its system D-Bus policy
  straight into a root-owned file.
- Web pages and QML (TASK-0566): Copilot's meeting notes and recap
  previews never show a picture or raw HTML from the service's Markdown;
  the camera gate in web pages decides with browser built-ins it keeps
  before the page runs, so a page can't replace them; the video app's
  frames and PowerPoint Cameo's messages are taken only from their own
  origin; and the OneDrive Copilot pane parses its tool addresses as URLs.
- Rust and desktop hardening (TASK-0565): picture cache ids are checked
  before they name a file; the Trouter session's credential stays out of
  debug logs; an unmute you asked for waits while a meeting needs your
  recording consent; third-party card pictures need TLS 1.2 and a public
  address; Loop token scopes and IC3 token links are checked as URLs;
  event template descriptions and Copilot's streamed answers are
  sanitized; OneDrive previews and Open in app copies are owner-only; the
  single-instance socket is used only in an owner-only runtime folder;
  and a Teams Room stops pairing after too many wrong codes for a meeting.
- Q25 low findings, second batch (TASK-0571): signing out of the first
  account removes its queued messages, drafts and answered chat requests
  (`teams-cli logout` removes them and the kept timelines too); Allow on
  a screen control request grants control only to the person the alert
  named; a call asked to start muted or held is so from its first frame;
  DTLS is taken only from addresses ICE checked, at version 1.2 or later,
  and TURN answers only from the relay's address and signed with your
  credentials; tokens stay on the services they're for across redirects,
  service addresses from the account and the OneDrive zip service are
  checked, and pre-authorized downloads never fall back to plain http;
  message HTML nests to a bounded depth and line heights follow only
  formatting; card pictures decide on SVG at the address they came from;
  app icons reach the window only from https; the video background player
  refuses formats it can't crop exactly; logs hide HLS keys, PKCE
  verifiers, device codes and Wi-Fi names; and caches of the account
  (picture cookie, license, chat sync, app entitlements) are cleared with
  the sign-in. Also: event highlights downloads never replace a file you
  have; a parked or transferred call ends any control of your screen;
  `teams-cli trouter` answers calls only with `--auto-answer`; folder
  uploads don't follow symbolic links; and Better Together and the room
  remote take a phone's or controller's commands only from that device.
- Reproducible builds (TASK-0527): the Ubuntu .debs, the AppImage and the
  tarball build bit-for-bit the same from the same source, wherever and
  whenever they're built (`SOURCE_DATE_EPOCH` from the tagged commit, no
  build paths in the binaries, sorted archives with fixed times), and a
  weekly workflow rebuilds them twice and compares.
  docs/security/reproducible-builds.md says how to check a release
  against your own build.
- Thanks to `Serph91P` for seven private security reports. Two led to
  0.4.0's fixes for card links and the TeamsJS app host (issues #34 and
  #35); the other five led to this hardening (TASK-0525): `OST_NO_KEYRING`
  keeps tokens in a file only when set to `1`, `true`, `yes` or `on`
  (`OST_NO_KEYRING=0` or an empty value no longer leaves the keyring); a
  previous desktop log left by an older version is made owner-only too;
  after a sign-out, web storage that couldn't be deleted is retried at the
  next start instead of being forgotten; a release attaches nothing unless
  CI passes on the tag's exact commit and never replaces a published
  release's files; and the pinned AUR host key has a written rotation
  procedure.
- Post-quantum readiness (NSA advisory PP-26-4956, December 2026;
  TASK-0519 to TASK-0522):
  - A cryptography inventory (docs/security/cryptography.md), and a
    CycloneDX 1.6 CBOM attached to every release as
    `ost-<version>.cbom.cdx.json`.
  - A crypto-agility policy (docs/security/crypto-agility.md).
  - Releases add `SHA512SUMS`, and an ML-DSA-87 (FIPS 204) signature over
    it and over the CBOM. `tools/verify-release.sh` checks both
    (docs/security/release-signing.md).
  - OST's HTTPS and WebSocket connections enforce TLS 1.2 as the minimum
    in OST itself and offer the hybrid X25519MLKEM768 first (OpenSSL 3.5
    or later). Microsoft's endpoints still pick P-384 or P-521.
  - The startup log records the key exchange offered.
  - `teams-cli tls-check` shows what each Microsoft service negotiates.
  - Calls with Teams now use AEAD_AES_256_GCM SRTP (RFC 7714) with ECDSA
    P-384 DTLS certificates and P-384 ECDHE. Teams desktop and Teams'
    media servers accept all three. AES-128-CM remains the fallback.
  - Calls log their DTLS-SRTP parameters.
- OneDrive and SharePoint: **Open in app** handed a file of any type to the
  desktop's app for it, so a shared `.desktop` entry, script or web page
  could reach `xdg-open` from one click. It now opens only documents and
  viewers' kinds (Office files, PDF, pictures, text, sound and video), as a
  meeting attachment's Preview does; anything else can be downloaded
  (TASK-0528). docs/security/input-validation.md lists every input OST
  takes from outside and what validates it.
- Meetings: a participant could hide from OST's People pane and stage by
  marking their own endpoint hidden. Only bots can be hidden now, as in
  Teams (TASK-0501).
- Supply chain (TASK-0514): every release now carries CycloneDX SBOMs
  (`ost-desktop-<version>.cdx.json`, `teams-cli-<version>.cdx.json` and
  `ost-<version>-bundled-libraries.cdx.json` for the AppImage's bundled
  libraries), listed in `SHA256SUMS`, attested, and bound to each package by
  SBOM attestations; the signed attestation bundles are attached as
  `ost-<version>.intoto.jsonl` for offline verification. SECURITY.md
  documents the provenance's SLSA level (Build L2), the verification
  commands and the dependency policy. OpenSSF Scorecard runs weekly,
  Dependabot proposes weekly updates, and the dependency audit also runs
  daily on `main`.
- The Loop host's lock file moves `ws` to 8.23.0 (GHSA-37g9-w4hg-h9qr). It
  was never part of the bundled `fluid-loader.js`, which is unchanged.
- `serde_json` moves to 1.0.157, which fixes RUSTSEC-2026-0649 (a
  `RawValue` read from a map skipped JSON validation) and
  RUSTSEC-2026-0650 (parsing a value from untrusted input could overflow
  the stack).
- Fixes from an independent security, performance and code-quality
  review of 0.4.2, each checked by hand first:
  - Message text shows as plain text everywhere (about 1,850 labels), so
    markup someone types can't load pictures; rich text is escaped where
    OST builds it (TASK-0459). One HTML sanitizer, built on the HTML
    standard's tokenizer, cleans every remote HTML field outside chat
    messages: calendar and event bodies, meeting info, Copilot answers,
    status notes, app link and connector cards (TASK-0508).
  - Calls: a compressed SDP offer that is empty, truncated or huge can't
    hang or exhaust OST; SRTP has a replay window and handles sequence
    rollover; bandwidth feedback counts only authenticated packets
    (TASK-0454). Recording, transcription and Copilot commands go only to
    the meeting's own recorder, call links get a token only on Microsoft's
    call services, and remote control input is applied only while you've
    granted control (TASK-0460).
  - Network input: no panics on multi-byte text at slice edges in
    messages, percent-decoding, Retry-After or logs (TASK-0456).
  - Apps: nested app sign-in mints tokens only for trusted origins; the
    print hook, Immersive Reader and the OneDrive Copilot pane check where
    their content goes (TASK-0462). App sign-in windows match domains with
    a URL parser; session cookies are no longer written to disk; and
    release builds ignore Qt WebEngine's remote debugging and Chromium
    flag variables, except a few GPU workarounds (TASK-0483).
  - Teams Rooms remote sessions end with their meeting and limit wrong
    pairing codes; Better Together and `msteams:` links are checked
    (TASK-0464).
  - Sign-in: a refresh that finishes after Sign Out no longer signs you
    back in, and a personal account's rotated refresh token is kept
    (TASK-0471). SharePoint token audiences are checked with one URL
    parser; downloads that carry tokens use one shared client with size
    caps; logs redact more (TASK-0458, TASK-0500).
  - State files OST writes (outbox, settings, accounts, caches) are
    owner-only and written under a lock, so two saves can't tear a file
    (TASK-0479).
  - Native code: every `unsafe` block is documented and audited
    (docs/security/unsafe-audit.md); C++ exceptions can't unwind into
    Rust; FFmpeg and video frame sizes are checked; a weekly job runs the
    tests under ASan, UBSan and Miri (TASK-0472, TASK-0509).
  - 18 fuzz targets cover every parser of network and peer input (SDP,
    SRTP, STUN, RTP and RTCP, Trouter, HTML, cards and more), with a
    weekly fuzzing workflow (TASK-0466).
  - Release builds no longer contain the test harness's timers
    (TASK-0482).
  - docs/security has a STRIDE threat model, the personal data flows and
    a hardening guide for organizations (TASK-0465).

### Changed

- Faster than Teams desktop on every speed metric of the 0.5.0 scoreboard
  (docs/perf/benchmarks.md, measured 2026-12-05: OST on a 4-core laptop,
  Teams desktop on a 6-core Windows 11 PC, medians of 5 runs):
  - start to the chat list: 2.22 s against 6.16 s cold, 1.43 s against
    5.84 s warm;
  - opening a 1:1 chat 73 ms against 582 ms, a group chat 111 ms against
    589 ms, a channel 224 ms against 422 ms, a post's thread 221 ms
    against 398 ms;
  - a sent message delivered in 250 ms against 794 ms; people search 48 ms
    against 477 ms, message search 468 ms against 732 ms;
  - joining a meeting 483 ms against 1.24 s; a call connected in 2.21 s
    against 2.68 s; OneDrive in 148 ms against 445 ms;
  - CPU at idle 0.1% against 2.8%, and in a call 4.7% against 26.2%;
  - memory: Teams desktop's working set is smaller at idle (see Known
    limits); after 20 chats OST uses less in every measure.
- What made it faster:
  - Start-up: views, menus and pickers are made when first needed; the
    chat list and names are kept from the last run; the chat list no
    longer waits for the sign-in renewal; nothing polls at idle
    (TASK-0455, TASK-0484, TASK-0491, TASK-0505).
  - Conversations: one round of requests, kept messages shown first and a
    keyed message list; a message row is made in 2.1 ms instead of 5.8 ms;
    a pushed message is shown from the push without fetching the chat
    again; a thread makes hover bars and Loop components when they're
    needed (TASK-0457, TASK-0493 to TASK-0496, TASK-0515, TASK-0546,
    TASK-0561).
  - Network: one pooled HTTP client with timeouts, a kept configuration
    and kept tokens; failed answers aren't cached and downloads stream
    (TASK-0458, TASK-0468).
  - OneDrive and SharePoint: listings are kept across runs, thumbnails
    update one tile at a time, lookups are batched, uploads stream, and
    Copy link takes one request (TASK-0470, TASK-0499, TASK-0511).
  - Calls: a call connects when Teams says it was accepted; video is drawn
    on the GPU from YUV frames; the window never waits on a call's
    network request (TASK-0489, TASK-0490, TASK-0497, TASK-0498,
    TASK-0506, TASK-0512). Your voice no longer runs up to a second late
    after a call starts (TASK-0461).
- Less memory in chats with bots' messages (TASK-0575): a bot's picture
  no longer downloads and keeps the whole app catalog, and pictures asked
  at the same time share one download. Opening `OST group test` now
  leaves OST at 649 MB PSS instead of 829–900 MB, and RAM after 20 chats
  is 647 MB instead of 878 MB. GIFs and stickers play from the disk cache
  without keeping their decoded frames, and still loop.
- A smaller AppImage (TASK-0550): 245 MB, down from 277 MB, so it's now
  smaller than Teams desktop's 274 MB installer. It leaves out the Qt parts
  OST never loads: QtTest, the Material, Universal and Imagine control
  styles, five unused QML modules, the serial GPS position plugin and
  Chromium's DevTools front end. It's also compressed harder (zstd level
  22, 1 MiB blocks) and starts as quickly. The tarball shrinks the same
  way.
- Less memory at idle (TASK-0492). A start no longer runs Qt WebEngine: a
  browser sign-in's tokens are renewed over HTTPS with its refresh token,
  as Teams on the web does, and the web view only signs in again silently
  in the hour before that token's 24 hours end, or when Microsoft refuses
  it. Its helper processes start with the first web page you open.
  Illustrations and pictures in views you haven't opened are no longer
  decoded.
- Icons are Fluent UI System Icons, pinned to a Fluent release and checked
  one by one; the icons that were copied from Teams are replaced by
  Fluent's (TASK-0452).
- The app bar as in Teams desktop: pinned apps that don't fit a short
  window move to View more apps; an app opened from View more apps leaves
  the bar when you pick another; View more apps' search is full height
  with a clear button and "No results found"; Shifts has its colored
  tile, and Events and Shifts have filled icons when selected (TASK-0554,
  TASK-0555, TASK-0556, TASK-0558, TASK-0559).

### Fixed

- Calls with Teams desktop: a 1:1 call answered after its first 20 s
  connected without audio or Share, and Leave failed; it now connects when
  the other side accepts (TASK-0478). Sharing after a hold no longer ends
  the call (TASK-0480). With Teams desktop 26334 and later, both sides'
  shares work in 1:1 calls either side places, and Give control is offered
  (TASK-0523, TASK-0524).
- A second call that rang out while you were in a meeting replaced the
  meeting window with "Call ended" (TASK-0481).
- Calls: a failed resume no longer leaves a call stuck on hold, and a
  screen share's portal session closes when the share ends (TASK-0473).
- Loop (More apps > Loop) no longer stays blank (TASK-0551).
- Quitting OST, and the background preload of Calendar and the call
  window, no longer crash (TASK-0510, TASK-0518).
- Calendar: editing a whole series from an occurrence on the other side of
  a daylight saving change no longer moves the series by an hour; a week
  or month with more than 250 events shows them all (TASK-0463,
  TASK-0488).
- Search with a quoted phrase finds results again; a forward without a
  note of its own keeps its reactions and cards; a resent message shows
  once; team settings containing commas save correctly (TASK-0487).
- After a network blip, older chats no longer stay hidden, and emoji and
  card pictures no longer stay blank for the session; folders with more
  than 200 items list them all (TASK-0468).
- When the first push registration failed, no messages or calls arrived
  for up to an hour (TASK-0467).
- Two saves at once could empty the queue of messages waiting to send
  (TASK-0479).
- Reopening a chat after Mark as unread marks it read again, as in Teams
  (TASK-0485).
- The hover bar of a short message, post or reply stays inside the
  message list instead of being cut off at its edge (TASK-0475).
- The app store's checkout works again; two profile cards opened at once
  each show their own person; a late answer for a chat or folder you've
  left no longer replaces what the open one shows (TASK-0477).

### Known limits

These are blocked by things outside OST's control. Each stays tracked in
its task.

- **No AUR packages yet** (TASK-0282, TASK-0284). The `ost` and `ost-bin`
  PKGBUILDs build and install on current Arch, and the release workflow
  publishes them once an AUR account exists. The AUR has closed account
  registration, with no date to reopen. On Arch, use the AppImage or the
  tarball until then.
- **A 1:1 call to a phone number isn't proven** (TASK-0354). Calls' dial
  pad reaches Microsoft, but the test account's phone number is still
  waiting on Microsoft's identity check, so Microsoft answers "No viable
  path" (rechecked 2026-12-06). Ringing a number into a call from its
  People pane doesn't need that number and connects (TASK-0347).
- **Recording with a personal account** (TASK-0390). **Record** always
  opens Plans and upgrades, even with a Microsoft 365 subscription. Seeing
  what Teams does for a subscriber needs a subscribed test account.
- **Personal accounts, not checked against Teams** (TASK-0287; accepted).
  Two parts of Teams for personal use can't be shown with the test
  accounts:
  - the limit on calls from chats with more than 20 people, which needs 21
    accounts;
  - what Microsoft 365 subscribers get.
  OST follows Teams' code for both.
- **Starting a chat with a personal account by email** (TASK-0289).
  Microsoft's people search doesn't return the personal test accounts'
  addresses: their "find me by email" privacy setting doesn't stay on. So
  starting such a chat from a work account isn't checked end to end. Chats
  the personal account starts, and chat requests, work.
- **Standout and Reporter in Teams desktop** (TASK-0342; accepted). When
  you present with Standout or Reporter, Teams desktop draws your camera
  with a black box where the background was cut out. OST viewers draw it
  cut out. Teams desktop cuts a presenter out only when the camera comes
  from Teams' own native media format. Microsoft's media servers don't
  forward that format from OST. OST already sends the same picture as
  Teams' camera does.

One measured loss remains, and it's OST's own to fix:

- **Memory at idle** (TASK-0492). After ten idle minutes, OST keeps
  652 MB resident (549 MB private), against Teams desktop's working set
  of 398 MB (264 MB private). Teams has committed more, 1694 MB against
  OST's 655 MB, but Windows trims most of it out of its working set,
  while Linux leaves a running app's memory resident. After 20 chats OST
  is below Teams in every measure (docs/perf/benchmarks.md).

## [0.4.2] - 2026-12-02

### Security

- Privacy: the video clip recorder could record from the system's default
  microphone instead of the one you chose, and it opened a microphone even
  with the mic turned off (it was only muted). It now opens only the
  microphone you chose (in the recorder, else `OST_MIC_DEVICE`, else
  Settings > Devices) and nothing at all when the mic is off. If the chosen
  microphone is missing, the clip records silence instead of falling back
  to another device. The recorder's Mic menu lists the microphones from
  Settings > Devices and checks the one actually recording (TASK-0425).

### Added

- Licences and notices in every package: `THIRD-PARTY-NOTICES.md` (OST
  desktop) and `THIRD-PARTY-NOTICES-teams-cli.md` now carry every
  dependency's full licence text and copyright lines, the Loop host's npm
  packages, the background-effects model and the assets. The AppImage
  family (AppImage, tarball, AUR `ost-bin`) adds `BUNDLED-LIBRARIES.md` for
  the Qt, FFmpeg and other libraries it bundles, with their sources, the
  LGPL notice and how to replace a library; the Flatpak adds the LGPL-3.0
  and GPL-3.0 texts. The .deb, .rpm, Flatpak, AppImage, tarball and AUR
  packages all install LICENSE and the notices, and the release workflow
  checks each package for them before publishing. The README names the
  project's contributors (TASK-0438).
- A channel reply's compose has Teams' Loop components and its + menu's
  Schedule message, Set delivery options (Standard or Important), Record
  video clip and Meet Now, in the posts list, the post view, thread windows
  and a Threads channel's thread. A scheduled reply waits at the end of its
  thread with "Sending on …", Edit and Delete, also in the post view,
  thread windows and the channel window. An Important reply shows
  IMPORTANT and the red "!" (TASK-0420, TASK-0424).
- Record video clip in the channel window's new post box and reply boxes.
  Closing the window discards a recording under way and any clip not yet
  posted (TASK-0434).
- The posts list and the post view show a reply's Loop component and video
  clip cards, and a post's and a reply's file cards, with Teams' preview
  area (TASK-0421, TASK-0424, TASK-0433).
- Undo on your own deleted post or reply in a channel's posts and its post
  view, for a day after you delete it, as Teams offers it (TASK-0418).
- @ in a channel lists the team's channels (General first, then the
  others) after its people, also in a Threads channel's thread, then Teams'
  automatic Team Owners tag and the team's bots, including those Teams
  offers that aren't installed yet (TASK-0416, TASK-0422, TASK-0426).
- Picking a bot in @ opens its command menu, as in Teams. Typing filters
  the commands, and the menu stays open when you delete the mention
  (TASK-0427, TASK-0444, TASK-0445).
- @ in chats lists the chat's bots. A 1:1 chat offers Copilot and Add agent
  for a bare @, and a group chat lists Everyone whatever you type
  (TASK-0437, TASK-0440).
- @ in the status note lists Teams' suggested people for a bare @ and
  searches from the first letter, as Teams does (TASK-0439).

### Changed

- Mentions go out as Teams sends them: a picked person, team, channel or
  tag is one mention in Teams' read-only form, with nothing after it. A
  space you type after a pick is the only space, and Backspace removes a
  mention a word at a time (TASK-0428, TASK-0435, TASK-0446, TASK-0449).
- The @ list opens and closes by Teams' rule: an @ at the start of a word
  within the last four words opens it, and it follows your typing with no
  length limit, in the compose box and the status note (TASK-0430,
  TASK-0437).
- @ in a chat finds only the chat's members, as Teams, and leaves out Share
  and Add agent where Teams does (chats with a personal-account or SMS
  member, external chats) (TASK-0441).
- Dates read as in Teams: a message less than seven whole days old shows
  its weekday ("Wednesday 8:34 AM"), older ones the date, with the year as
  M/d/yy before this year. Call rows in the post view show their day
  ("Yesterday 9:23 AM Meeting started"). Day dividers, search results, Find
  in chat and Activity follow Teams' own format for each place (TASK-0450,
  TASK-0451).
- The channel window and the post window use Teams' wide layout from 720 px
  wide: cards at most 910 px wide and centred, names and times on one line
  (TASK-0423). File cards are 242 px wide in a window under 1024 px, 320
  from 1024 px.
- The post view lists the "Meeting started" rows of a reply's Meet Now
  where they came, as Teams (TASK-0431).
- Cancelling a scheduled channel reply leaves Teams' "This message has been
  deleted." row in its thread, and the scheduled row has Teams' lines above
  and below it (TASK-0442, TASK-0448).

### Fixed

- A file from this device sent in a channel (a post, a reply, a Threads
  channel or the channel's window) now goes to the channel's folder in the
  team's SharePoint library, as Teams sends it, instead of the sender's
  OneDrive (TASK-0421).
- Ending a reply's Meet Now now leaves Teams' "Meeting ended" row in the
  post's thread.
- When the sandbox that runs OneDrive's agent code stops unexpectedly, the
  error says how it stopped (TASK-0419).
- No more binding-loop warnings from the post view, Settings and the chat
  list at start-up (TASK-0432, TASK-0443).

## [0.4.1] - 2026-12-01

### Added

- A .deb for Ubuntu 26.10 (`ost-desktop_<version>-1.ubuntu26.10_amd64.deb`
  and `teams-cli_<version>-1.ubuntu26.10_amd64.deb`), built in Ubuntu 26.10
  against its Qt 6.11, in `SHA256SUMS` and with a build-provenance
  attestation like every release file. The Ubuntu 26.04 .deb doesn't
  install on 26.10: it needs Qt 6.10's private ABI. CI builds the 26.10
  package, installs it with apt and starts the app headless on every change.
- Join on this device, as in Teams: when your account is already in a
  meeting on another device, joining it in OST asks "How would you like to
  join on this device?". Add this device joins with no audio and the camera
  off and leaves the other device in; Transfer to this device moves the
  meeting here and the other device leaves. A device the meeting moves away
  from shows "This device is no longer in the meeting." and closes its
  window, in OST and in Teams.
- "You're in … on another device. Want to join on this one?": Teams'
  banner, with Join call and Close, in the main window, every pop-out, the
  pre-join and the meeting window.
- The pre-join and the meeting window have Teams' title row and menu: Pin
  window on top (Ctrl+Shift+T), a Zoom row (Zoom out, Zoom in, Reset zoom)
  and Report a problem. Every pop-out's menu has the Zoom row too, and zoom
  is one level for every window, as in Teams.
- Open in new window for OneDrive and Calendar in the app bar's menu. Each
  window keeps its own folder or week, and its actions answer in that
  window.
- Communities in the chat list: your Viva Engage communities, which open
  their community page beside the list as in Teams.
- See more in the chat list (20 chats, then 25 more each time, with the
  count of unread chats below; communities 10 at a time), and Teams'
  tooltips on chat, channel, team and community rows.
- Find in Settings searches every setting, not just page names, as Teams
  does: "Category > setting" results that open the page at that setting, a
  clear button, keyboard navigation and Teams' empty state.
- An Activity channel item (reply, mention, reaction) opens its post beside
  the feed, with its replies, Reply in thread, Go to channel, Open in new
  window, Copilot and Find in post, and scrolls to the item's message. A
  message that's gone shows "This message has been deleted." or "Unable to
  find the message".
- Reply in thread in a channel's posts opens Teams' full reply box in
  place, with @ mentions, formatting, attachments and emoji. Several can be
  open at once, and each keeps its draft while the channel updates or you
  switch channels. Esc closes an empty box, and Discard asks first.
- @ in a channel suggests the channel's people: its members for a bare "@",
  then Teams' people search as you type a name, followed by the team, the
  channel and tags.
- Profile cards show when someone is next free ("Free at 8:00 AM", "Free
  on 11/30", out of office), their work hours and local time, and "Last
  seen" for Away and Be right back as well as Offline. The Profile tab has
  Teams' two-column contact information with Copy.
- Presence on the pictures of channel posts and replies.
- A channel with no posts shows Teams' welcome picture and text.
- Phone-number calls in the Calls history: named by the number, with Teams'
  picture and External badge, Call back, Add to speed dial, Add contact,
  Block / Unblock and Report call. Report a concern offers to block the
  number.
- Loop components in a meeting's chat pane and in a chat's pop-out window.

### Changed

- Meeting chats read as in Teams: "Meeting started" while the meeting
  runs, "joined the conversation." for someone who joins by themselves, the
  meeting's chat settings ("Chat has been turned on for this meeting."), and
  the Attendance card only where Teams shows it (organizers, five minutes
  after the end, not in a chat of one or two people). The meeting pane's
  compose box is compact, as Teams'.
- More ▸ Facilitator turns Facilitator on and off; its chevron holds Enable
  voice. The Meet now name box is Teams' input box.
- Calendar: on a Sunday, Work week shows the coming week. Tiles show the
  organizer and location as Outlook does, and all-day bars show them too.
  In a narrow window, Today, Meet now and New become icons below 1000 px,
  the side pane folds into an overlay, and toolbar items go into "…" in
  Teams' order. Today's icon points toward today when it's out of view.
- Menus open where Teams opens them: below their button, or above it when
  there's no room, and never off the window. A channel row's menu has
  Teams' items. Settings and more, Feedback and the profile flyout close
  with Esc or a click outside, and switching apps moves the keyboard into
  the new app.
- OneDrive at narrow widths: the side pane hides below 1024 px, the filter
  pills fold to icons or one "All ▾" menu, and the dropped columns'
  activity, people and dates move into the Name cell, as in Teams. Agent in
  the file type menus has the colour Copilot icon, and View more apps has
  Teams' app tiles.
- Activity opens its newest item when you open it, and reply items read
  "replied to message" or "… in a thread" as in Teams, with "This message
  has been deleted." for a deleted message.
- Mentions comes from Teams' own mentions list, with Teams' rows, Save,
  Mark as read / unread and Go to conversation. Quick views show times as
  Teams does (the time today, else the date), and Saved and Followed
  threads have their chat's picture.
- A message's ··· menu lists its secondary items by how often you use
  them, the same order Teams shows.
- Building from source: an unchanged desktop build no longer reruns its
  build script and rebuilds all the QML each time, and adding a QML or
  JavaScript file rebuilds as it should.

### Fixed

- The chat list's filter pills keep Teams' order (Meeting chats and
  Communities could come first).
- The Chat badge no longer counts hidden breakout room chats.
- Any kind of new message makes a chat unread, as in Teams, and a group
  chat you left stays in the list with its unread state.
- "Seen" no longer shows when some members have read receipts off, and Read
  by counts the chat's members. Mentions no longer shows an unread mention
  as read, or mentions from a deleted team's channels.
- Clicking a channel's or team's ··· no longer opens the channel or folds
  the team as well, so Esc closes its menu. Calendar event cards take the
  keyboard, and Esc puts it back on the event.
- App bar tooltips are no longer hidden behind the panes.
- An org-wide team's General no longer shows "Unknown user added … to the
  chat." for every member change.
- Other people's deleted posts and replies in a channel show Teams'
  "This message has been deleted." instead of disappearing, in the channel
  and in its post view. A reply that was sent twice shows once.
- Go to today in the calendar's "…" menu has its icon.

### Security

Follow-ups to a public review of 0.2.1 (TASK-0412):

- Signing out of your first account while other accounts stay signed in
  now deletes its web profile (cookies, local storage, IndexedDB, cache,
  service workers) as its window closes, instead of at its next start.
  Other accounts' web profiles are untouched.
- Release builds no longer contain the test harness's QML: the script
  runners that evaluated JavaScript from harness launch flags
  (`--cal-page-steps`, `--loop-steps`) and the QtTest-driven checks are
  compiled only with the `test-harness` feature, and CI checks that the
  release build leaves them out. The engine's traffic-dump and endpoint
  override variables (`OST_TROUTER_DUMP_DIR`, `OST_DUMP_RTP`,
  `OST_DUMP_MIC`, `OST_PICKER_DEBUG`, `TEAMS_EPCONV_URL`) only work in
  test-harness builds.
- The Flatpak no longer has access to the session's Secret Service
  (`--talk-name=org.freedesktop.secrets` is gone). It keeps the sign-in
  sealed with a secret of its own from the desktop's Secret portal
  (GNOME Keyring, KWallet). After updating, sign in to the Flatpak once
  more, then delete the old keyring entry, which the sandbox can no longer
  reach: `secret-tool clear service ost username
  teams-tokens@io.github.RandyNorthrup.ost` (the log names it too).
- Logs redact JSON fields by name (any `…token`, `…secret` or `…password`
  key, `Authorization`, `sig`, `client_secret`…, also in JSON inside a
  string or in a body cut short), meeting passcodes, sharing links
  (`/:w:/…`, `1drv.ms`, `?e=`, `?share=`) and `authkey`. The log file also
  masks e-mail addresses, phone numbers, names and message text, and is
  created owner-only (0600). Qt's and QML's own messages (which went to
  stderr unredacted) now pass through the same redaction; stderr of a
  release build started from the desktop (kept by the session's journal)
  masks people as the log file does. A calendar test hook no longer prints
  calendar replies (people's addresses) outside `--cal-test`.
- The Bluetooth headset call setup's documentation says that nothing runs
  it for you and how to undo it by hand; the PipeWire notes no longer say
  `--yes` skips the ModemManager question (it never did).
