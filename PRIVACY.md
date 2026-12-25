# Privacy

OST is a Microsoft Teams client. It talks to the same services Teams does,
only for your signed-in account, and only to do what you ask it to. Your
organization's Microsoft 365 policies apply as they do in Teams.

OST has no telemetry, no analytics and no crash reporting, and sends
nothing to the OST project. The few things it fetches from outside
Microsoft are listed below.

## Who OST talks to

**Microsoft, for your account** (all over HTTPS):

- Teams and Skype services: `teams.microsoft.com`, `teams.cloud.microsoft`,
  `teams.live.com`, `*.trouter.teams.microsoft.com` and `*.trouter.io`
  (notifications), `*.skype.com` (registrar, chat, presence, calls),
  `ic3.teams.office.com`, `config.teams.microsoft.com` (Teams' feature
  settings), `urlp.sfbassets.com` (link-preview pictures, through Teams'
  preview service).
- Sign-in: `login.microsoftonline.com`, `login.microsoft.com`.
- Microsoft Graph: `graph.microsoft.com`.
- Microsoft 365: `substrate.office.com` (search), `outlook.office.com`,
  your organization's `*.sharepoint.com` (files, OneDrive),
  `*.officeapps.live.com` (Office viewers), Loop, Whiteboard and Copilot
  (Write with Copilot sends your draft to `augloop.office.com`, only when
  you ask it to).
- Decorate (Teams Premium's AI backgrounds in Video effects): when you
  press **Generate backgrounds** or **Generate more**, OST takes one still
  picture from your camera and sends it with the theme you chose to Teams'
  service (`teams.microsoft.com`), as Teams does; the view says so before
  you press it. Nothing is taken or sent before that button. The picture
  is kept in memory only, and the backgrounds that come back are shown
  from memory until you clear them, close the view or save one.
- Microsoft's content networks for Teams' own resources:
  `statics.teams.cdn.office.net` (backgrounds, Teams' translated strings),
  `teams.public.onecdn.static.microsoft` (emoji), `res.public.onecdn.static.microsoft`
  (video clip music), `res.cdn.office.net`.
- Calls and meetings connect to Microsoft's media relays and servers that
  Teams' services hand out for each call.

The Microsoft 365 web apps that OST shows inside its window (as Teams does)
run Microsoft's own web code, which can send Microsoft its usual web-app
telemetry. OST neither adds to it nor blocks it. Other Teams apps and tabs
you open (from your organization or the Teams store) load their
publisher's own site, which gets what Teams gives an app: your name,
sign-in address and organization id, and a sign-in for that app.

**Others:**

- **GitHub** (`api.github.com`): OST checks for a new OST release 20 seconds
  after it starts and then once a day, as Teams checks for updates. GitHub
  sees your IP address and OST's version (the request's user agent,
  `ost/<version>`); nothing else is sent.
- **Giphy** (`media*.giphy.com`): GIF search goes through Teams' service,
  but the GIF pictures load straight from Giphy while the GIF picker is
  open or a message shows a GIF, as in Teams. With **Settings ▸ Privacy ▸
  Optional connected experiences** off, the picker has no GIFs and link
  previews are off too; GIFs in messages you receive still load from Giphy.
- **Hugging Face** (`huggingface.co`) and **GitHub** (`github.com`): two
  models download the first time you use the feature that needs them, and
  are checked against a pinned SHA-256: sign language detection (when you
  turn it on in a meeting) and Voice isolation (when it has a voice
  profile). The background effects model is part of OST.
- **The Diagnostic Data Viewer**, only when you turn it on, streams to the
  address you enter: over plain HTTP only to this device (a loopback
  address), otherwise only to an `https://` address.
- **Card pictures**: a card a bot, connector or person sends can name a
  picture on any `https://` site. OST loads it when the message shows,
  without any sign-in or cookies, so that site sees your IP address.
- **Pictures in message text**: in a few places (notification banners, the
  chat list's previews and some cards) OST currently draws text from other
  people as formatted text, so a picture address typed into a message is
  loaded from its site when the message arrives. This is a bug being fixed;
  see the [threat model](docs/security/threat-model.md#tb2-other-teams-users-and-their-messages-cards-and-files).

Links to other sites (LinkedIn, Clipchamp, app publishers' pages) open in
your browser.

## Where the sign-in lives

OST keeps your sign-in tokens (access, refresh, Skype, Graph and calling
tokens) as one entry in your desktop keyring through the Secret Service
(GNOME Keyring, KWallet, KeePassXC): service `ost`, account `teams-tokens`
(`teams-tokens:<profile>` for another account, with `@io.github.RandyNorthrup.ost`
added in the Flatpak). Any app of yours that can unlock the keyring can read
it, as with any Secret Service secret.

The Flatpak doesn't use the Secret Service: it has no access to it, so it
can't see other apps' secrets. It asks the desktop's Secret portal (GNOME
Keyring or KWallet) for a secret of OST's own, kept in your keyring, and
keeps the tokens sealed with it (AES-256 encrypted and authenticated) in
`~/.var/app/io.github.RandyNorthrup.ost/config/teams-cli/tokens.sealed`
(`profiles/<name>/tokens.sealed` for another account), readable only by
you. A copy of that file is useless without the secret in your keyring.
The Flatpak up to 0.4.0 kept the sign-in in the Secret Service instead; the
sandbox can no longer reach that entry, so after updating you sign in again
and remove the old copy yourself:
`secret-tool clear service ost username teams-tokens@io.github.RandyNorthrup.ost`
(or delete it in Seahorse or KWalletManager). OST's log names the command
when it finds such a sign-in.

Without a working keyring, OST keeps the tokens in memory only, and you
sign in again the next time it starts; Settings ▸ Accounts and orgs says so.
Only if you choose **Stay signed in without a keyring** there (or set
`OST_NO_KEYRING=1`) are they written to `~/.config/teams-cli/config.toml`,
readable only by you (mode 0600) but not encrypted. Tokens an older OST
left in that file move to the keyring once it works.

OST sends a token only over HTTPS and only to the Microsoft service it is
for; pictures from other sites (in cards and link previews) load without
any sign-in. A few call-related addresses that Teams' services hand out
(the meeting recorder's command address, some call-controller links,
Trouter's session request) don't get this check yet; fixes are in
progress (see the [threat model](docs/security/threat-model.md#tb1-microsoft-services-over-tls)).

Signing in also leaves Microsoft's sign-in cookies in OST's web profile
(`~/.local/share/OST/QtWebEngine/ost-apps`, `ost-apps-<profile>` for
another account), which the embedded Microsoft 365 apps use too. Each
account has its own.

Signing out deletes the tokens, removes the account from OST's account
list, and deletes that account's web profile (cookies, local storage,
IndexedDB, cache, service workers) and nothing of your other accounts'.
When it was your only account, OST restarts and deletes it before the web
profile opens again; when other accounts stay signed in, the account's
window closes and its web profile is deleted as it quits (an added
account's whole profile folder goes with it). The account's drafts,
unsent messages, chat request answers and kept timelines go too. It
leaves the other caches, the list of downloads, the account switcher's
recent chats, Teams' "top people" list, the log, support and feedback
folders, and the temporary files listed below; delete them to remove
them. Call backgrounds you added or saved from Decorate are kept per
device, not per account, as in Teams, so signing out doesn't remove
them. Signing out with `teams-cli logout` (the terminal client) deletes
the tokens, the drafts, unsent messages, chat request answers and kept
timelines at once, and the web profile when the desktop app next starts.

## What OST stores on your computer

Almost everything is in your home folder. Most personal files are
readable only by you; the exceptions are listed after the table.

| Where | What |
| --- | --- |
| `~/.config/teams-cli/` | `config.toml` (your tenant, name, sign-in address, service endpoints and licenses; the tokens only if you chose **Stay signed in without a keyring**), `accounts.json` (your signed-in accounts), `hub.json` and `hub-pins.json` (each account's unread counts and recent chats, for the account switcher), `topn-people.json` (Teams' list of the people you work with most), `chat-list.json` (the chat list as last shown: chats' names, last-message previews and unread marks, shown at the next start until the service's list is in) and `chat-names.json` (group chats' member IDs and those people's names, for the chats' generated names), both owner-only and deleted when you sign out, `calling-endpoint-id` (a random ID for this device's calls), `tokens.sealed` (Flatpak only). Other accounts are in `profiles/<name>/`. |
| `~/.config/ost/` | `desktop.json` (OST's settings), `ddv.json` (Diagnostic Data Viewer). |
| `~/.config/autostart/ost-desktop.desktop` | Only while **Auto-start OST** is on. |
| `~/.local/state/ost/` | The log (`ost-desktop.log`), unsent drafts and messages (`drafts.json`, `outbox.json`), your answers to chat requests (`chat-requests.json`), and the list of files you downloaded with OST (`downloads.json`, the last 200). |
| `~/.cache/ost/timelines[-<profile>]/` | The newest 100 messages of the last 64 chats, channels and post threads you opened (`<hash>.json`, readable only by you), so they show at once the next time while they load again, as Teams keeps messages in its own store. Only the account that wrote them and the same OST build read them. Deleted when you sign out or remove the account. |
| `~/.cache/ost/` | Message images, profile pictures, card pictures, video clips, recordings, file thumbnails and previews, copies of files you opened in a desktop app, meeting attachments you previewed, emoji, Teams' translated strings and feature settings, call backgrounds, downloaded models, and feedback reports. Nothing is deleted automatically. Safe to delete; OST fetches what it needs again. |
| `~/.local/share/ost/backgrounds/uploads/` | Call backgrounds you added, and the ones you saved from Decorate (`<id>.jpeg`, `<id>_thumb.jpeg` and `<id>.json` with the theme; readable only by you). Like Teams', they are kept per device, not per account, so signing out doesn't remove them; remove one from its tile's menu. |
| `~/.local/share/ost/hfp-calls/` | Only after the Bluetooth headset setup: what it changed, for `--uninstall`. |
| `~/.local/share/OST/QtWebEngine/ost-apps[-<profile>]`, `~/.cache/OST/QtWebEngine/ost-apps[-<profile>]` | The web profile: cookies, site storage and cache of the sign-in and the embedded Microsoft 365 apps. Removed when you sign out. |
| Your Downloads folder | Files you download (Settings can change the folder). |
| `~/Desktop/OST Support Logs <time>/` | Only after Help ▸ Collect Support Files: a copy of the log. |
| `~/.local/share/applications/io.github.RandyNorthrup.ost.desktop` | Only when OST wasn't installed from a package (and not in the Flatpak): its launcher entry, so the launcher can show the unread count. |
| `~/.cache/ost/capture/` | Event branding pictures: the crops you make for event forms. |

OST writes its own state files readable only by you (`outbox.json`,
`downloads.json`, `ddv.json`, `chat-requests.json`, `topn-people.json`,
`calling-endpoint-id` and the others), and makes `~/.cache/ost`,
`~/.config/ost` and `~/.local/state/ost` readable only by you when it
starts. Qt WebEngine keeps the web profile in folders only you can read.
(See the
[threat model](docs/security/threat-model.md#tb6-the-local-file-system).)

The protocol research variables (`OST_TROUTER_DUMP_DIR`, `OST_DUMP_RTP`,
`OST_DUMP_MIC`, `OST_PICKER_DEBUG`, `TEAMS_EPCONV_URL`) only work in
development builds with the test harness; released packages ignore them.

The log records what OST does at the `info` level (sign-in and call
states, the services it called, errors). It's written to keep to shapes
and states, not message text. Before a line is written, OST takes out:

- every credential: tokens (JWTs, refresh, ID, Skype and Microsoft
  account tokens), `Authorization` and cookie headers in any form, client
  secrets and passwords, signed-address parameters (SAS `sig`, `tempauth`,
  `authkey`), sign-in codes, meeting passcodes (`?p=`) and sharing links
  (SharePoint's and OneDrive's `/:w:/…` and `1drv.ms` links, `?e=`,
  `?share=`). Fields are matched by name in any JSON the line holds
  (`access_token`, `refreshToken`, `client_secret`…, also in JSON carried
  inside a string), and by pattern elsewhere.
- what identifies people: e-mail addresses and UPNs, phone numbers, names
  and message text in JSON fields (`displayName`, `content`, `subject`…)
  and the owner part of personal OneDrive addresses.

The log file (mode 0600) gets both, and so does what OST writes to stderr
(its own log lines and the interface's messages) when it was started from
the desktop, where the session's journal keeps it; run from a terminal,
stderr loses the credentials but keeps the names. The log is rewritten each
time OST starts. With **Extended diagnostics data** on, it keeps adding to
it across starts. Whenever the log passes 64 MB, at a start or while OST
runs, it's moved to `ost-desktop.previous.log` and a new one begins.
Help ▸ **Collect Support Files** copies it to a folder on your Desktop;
feedback that shares log lines also masks every quoted value, ids and
addresses' queries (see below). Look through the log before you send it to
anyone.

To remove everything: sign out of every account, delete the folders above,
and delete every `ost` entry in your keyring (there's one per account:
`teams-tokens`, `teams-tokens:<profile>` for each added account). Use
Seahorse, KWalletManager or your keyring's app, or
`secret-tool clear service ost`, which removes all of them. In the Flatpak,
the same folders are under `~/.var/app/io.github.RandyNorthrup.ost/`, and
the secret the Secret portal keeps for OST is in your keyring too.

## The Flatpak's permissions

The Flatpak asks only for what OST uses; each permission is explained in
its manifest (`desktop/packaging/flatpak/io.github.RandyNorthrup.ost.yml`):

- **Network**: OST is a client of Microsoft's online services and does
  nothing without it: sign-in, chat and presence, calls and meetings, and
  the embedded web apps. Flatpak has no narrower network permission.
- **Wayland, or X11** where there's no Wayland session (with X11's shared
  memory, which X11 rendering needs).
- **The GPU** only. Cameras come through the desktop's camera portal,
  which asks you once and then shows OST only the cameras (PipeWire's);
  no other devices are visible. Headsets' call buttons, lights and ring
  (HID) would need access to all devices, so they aren't available in the
  Flatpak: use the .deb, .rpm or AppImage for them.
- **PipeWire and PulseAudio**: microphones, speakers, ringtones and the
  screen-share streams the desktop's portal hands over. With PulseAudio,
  Flatpak also shows the sandbox the sound card nodes (`/dev/snd`); OST
  doesn't open them.
- **Downloads folder** only: downloaded files go there without a dialog,
  as in Teams. Nothing else in your home folder is visible to it. (The file
  chooser portal grants one file per dialog, so it can't do this without
  asking at every download.)
- **Session bus names**: notifications, the tray icon and launcher badge.
  Not KDE's KWin (so on Plasma the Flatpak can't keep OST's own windows
  out of screen shares), and not the keyring: the sign-in is sealed with a secret from the Secret portal
  (see [Where the sign-in lives](#where-the-sign-in-lives)).
- **System bus names**: logind (OST reads the lock state: away when the
  screen locks), NetworkManager (OST reads the Wi-Fi network's name for
  work location), BlueZ (a Bluetooth LE scan for nearby Teams Rooms while
  the pre-join screen looks for them, and during proximity checks; nothing
  is paired or changed). In room mode (OST running as a Teams Rooms device,
  which you turn on), OST also advertises a Bluetooth beacon through BlueZ
  so that nearby Teams clients can find the room. Flatpak grants each of
  these services whole: it can't limit a grant to reading or to some
  methods, so the services' own rules (polkit) decide what the sandbox may
  ask of them.

The KDE runtime adds read access to KDE's global settings (`kdeglobals`:
theme, fonts) and the bus names KDE apps use to follow settings changes and
the global menu.

Screen sharing, opening links and picking files go through the desktop
portals, which ask you each time.

## Optional system changes

OST's packages install their files under `/usr` like any package and change
nothing else. Only one optional setup changes your system: Bluetooth
headset answer and hang-up buttons on stock PipeWire
(`sh /usr/share/ost-desktop/install-hfp-calls.sh`; in the AppImage
tarball, `packaging/install-hfp-calls.sh`). Before it changes anything it
lists every change and asks; `--dry-run` only lists them:

1. `~/.config/wireplumber/wireplumber.conf.d/ost-hfp-calls.conf`: PipeWire's
   Bluetooth gateway hands a headset's answer and hang-up to OST's calls
   (never to a real modem's). WirePlumber is restarted.
2. `/etc/dbus-1/system.d/ost-hfp-calls.conf` (with `sudo`): your user may
   own ModemManager's name on the system bus, where OST offers its calls to
   PipeWire. While ModemManager is off, any program you run could take
   that name, and system services that read modems there (NetworkManager,
   GeoClue) would see what it offers. Other users gain no rights, but they
   can list the calls OST offers there (their state, as they can a real
   modem's calls); the caller's name goes only to your PipeWire's gateway.
3. ModemManager, only if it runs without a modem and only with your
   separate yes (or `--disable-modemmanager`): it's stopped and disabled,
   so OST can take its name. A modem plugged in later isn't detected until
   it's enabled again. With a modem, ModemManager is never touched.

Nothing runs this setup for you: no package's install script and no OST
start does. `--uninstall` puts everything back as it was: files it replaced
are restored, the ones it added removed, and ModemManager enabled and
started again if it was. By hand, without the script:

```sh
rm ~/.config/wireplumber/wireplumber.conf.d/ost-hfp-calls.conf
sudo rm /etc/dbus-1/system.d/ost-hfp-calls.conf
sudo systemctl enable --now ModemManager   # only if the setup disabled it
systemctl --user restart wireplumber
```

The headset's mute button works without any of this.

## Feedback

Feedback ▸ Report a problem and Give a compliment (the same forms Teams uses
to send feedback to Microsoft) open a **public** issue on
[the OST GitHub repo](https://github.com/RandyNorthrup/ost/issues).
OST doesn't post anything itself. When you select **Submit**, OST shows
what GitHub will receive before your browser opens, and you choose how to
continue:

- **Open filled-in form**: the issue form opens with a title made from your
  text's first line, your text, and your answer to **May we contact you
  about your feedback?** These are part of the page's address, so **GitHub
  receives them as soon as the page opens, even if you never select
  Create**. Nothing else is in the address.
- **Copy text and open a blank form**: your text goes on the clipboard and
  an empty issue form opens. GitHub gets nothing you typed until you paste
  it in and select **Create**.

Either way you can review and edit the issue, and you decide whether to
submit it, under your own GitHub account.

Everything else stays in a folder on your device that OST opens for you
(`~/.cache/ost/feedback/<time>/`), for you to review and attach yourself
if you want to:

- **OST report details.txt**: OST's version, your operating system, where
  in OST you sent the feedback from, and the names of the screenshots and
  files you added.
- If you answer **Yes, share**: the most recent lines of OST's log, in the
  same file. Names, e-mail addresses, phone numbers, ids, chat and message
  text, addresses' query parameters and tokens are masked first.
- Your screenshots and files.

Replies come on the issue. Your e-mail address is never added.

Feedback on suggested replies opens the filled-in form: the form says,
before you select **Send**, that GitHub receives your comment (or the
reasons you picked) as soon as the page opens, even if you never select
Create. The details, including the message the suggestions were for when
you choose to attach it, are saved in a file for you to review and attach.

Feedback ▸ Suggest a feature opens the repo's
[Ideas](https://github.com/RandyNorthrup/ost/discussions/categories/ideas)
discussions. Like Microsoft's feedback portal, these are public.

Help (F1) is bundled with OST and works offline.

## View Diagnostic Data

Settings ▸ Privacy ▸ View Diagnostic Data lists what OST has sent (update
checks, feedback). With **Enable data viewing** on and a connection string
entered, it also streams those events to Microsoft's Diagnostic Data
Viewer for 24 hours. Unlike Teams, OST streams over plain HTTP only to this
device (a loopback address such as `127.0.0.1:7070`); a viewer on another
device needs an `https://` address, or a port forwarded to it over SSH.
