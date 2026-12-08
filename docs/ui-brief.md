# UI-Brief: OST GPUI

Stand 2026-12-08 · Design-Canvas: https://claude.ai/artifact/17nnJTg9szxu6Mj3HEgRqg (privat)
Technische Grundlage: [gpui-feasibility.md](gpui-feasibility.md)

## Ziel

Ein privater, schneller Teams-Client für Linux (Wayland) auf GPUI/gpui-kit über der OST-Engine.
**Kein Teams-Look**, sondern eine moderne Power-User-Oberfläche mit wenig Reibung, die Multitasking unterstützt.
Wenig Speicherverbrauch und gute Performance sind Anforderungen. Barrierefreiheit hat vorerst keine Priorität.

## Umfang

| Drin | Draußen (vorerst) |
|---|---|
| Chats 1:1 und in Gruppen | Loop, Apps/Tabs, PowerPoint Live, Whiteboard |
| Teams und Kanäle (Posts und Threads) | Copilot, Store, Viva Engage |
| Meetings mit Video und Bildschirmfreigabe (empfangen und senden) | Town Halls, Webinare, Breakout-Rooms |
| Aktivität mit Desktop-Benachrichtigungen | Rooms, Better Together |
| Kalender (Ansicht, Zusagen, Beitreten, einfache Termine) | Telefonie-Funktionen wie Weiterleitung und Delegation |

## Prinzipien

1. **Tastatur zuerst.** Eine Befehlspalette (`Ctrl K`) für Ziele (Chats, Kanäle, Personen, Termine) und Befehle. Jede
   häufige Aktion hat ein Kürzel. Präfixe: `>` Befehle, `@` Personen, `#` Kanäle, `/` Nachrichtensuche.
2. **Multitasking wie in einem Editor.** Panes mit Tabs, die sich teilen lassen (`Ctrl \`). Chat, Kanal-Thread,
   Meeting, Kalender und Aktivität sind gleichwertige Pane-Inhalte. `Ctrl Enter` in der Palette öffnet ein Ziel im Split.
3. **Ein Meeting ist ein Pane, kein Modalfenster.** Wer gerade nicht hinsieht, sieht das Meeting als angedockte
   Mini-Kachel. Ein Meeting lässt sich in ein eigenes Fenster ablösen.
4. **Ruhige, dichte Darstellung.** Ein dunkles Theme zuerst, kompakte Zeilen und nur ein Akzent. Orange ist
   ausschließlich für „live“ (laufender Anruf) reserviert.
5. **Ungelesenes steht vorn.** Die Sidebar ist nach Angeheftet, Ungelesen und Zuletzt gegliedert, mit Filtern. `Alt ↑↓` springt zum nächsten Ungelesenen.
6. **Markdown statt Formatierungsleiste.** Der Composer nimmt Markdown entgegen. Beim Senden wird es in Teams-HTML umgewandelt
   (fett, kursiv, durchgestrichen, Inline-Code, Codeblock mit Sprache, Listen, Zitate, Links, Tabellen, Überschriften 1–3).
   Eine Vorschau lässt sich per Kürzel einblenden. `@` öffnet die Autovervollständigung für Erwähnungen.

## Technische Leitplanken (für das Design wichtig)

- **Bausteine von gpui-kit 0.13:** `virtual_list`, `sidebar`, `dock` (Panels, Tabs, Splits), `title_bar`, `menu`,
  `popover`, `dialog`, `notification`, `avatar`, `badge`, `input`, `text` (Markdown-Render), `time` (Datumsauswahl),
  `table`, `kbd`, `tooltip`, `command`, `tab`, `resizable`, `skeleton`. Alles, was sich daraus bauen lässt, ist günstig.
- **Video:** Videos werden als Bildtexturen dargestellt. Getestet sind 30 fps bei 1080p mit 2,3 ms CPU pro Frame.
  Die Engine empfängt **bis zu 9 Kamera-Videos und eine Bildschirmfreigabe** gleichzeitig. Ein Layout mit Bühne und Filmstreifen
  oder eine 3×3-Galerie passt genau dazu. Die 9 ist kein festes Teams-Limit, sondern OSTs Wahl: Teams Web bekommt 9
  Empfangsplätze angeboten, Teams selbst zeigt bis zu 49 Personen pro Seite. Ob der Server mehr Plätze zulässt, ist ungeklärt
  (`docs/spec/meeting-video.md`). Die Plätze lassen sich jederzeit neu belegen (Seite wechseln, Sprecher folgen, anheften).
  Video wird nur für sichtbare Kacheln angefordert. Wer gerade nicht sichtbar ist, erscheint als Avatar.
- **Keine eingebetteten Webseiten** unter Wayland. Links öffnen im Browser.
- **Keine Animationen.** Views, Panes, Tabs, Popover, Dialoge und Sidebar wechseln sofort, ohne Übergänge, Fades oder Slides.
  Erlaubt sind nur Fortschrittsanzeigen (Spinner, Ladebalken) und Live-Indikatoren wie die Sprecheranzeige.
- **Fenster:** ein Haupt-Workspace und optional abgelöste Fenster für Meetings oder Chats.
- **Benachrichtigungen** laufen über das System (freedesktop) und als Zähler in der Rail/Sidebar.

## Verfügbare Daten je Bereich (aus der Engine)

**Chatliste:**
- Name, ob Gruppe oder 1:1, Vorschau der letzten Nachricht (Absender, Zeit, Systemtext kursiv)
- ungelesen (nur ja/nein, keine Anzahl), stummgeschaltet, ausgeblendet, Chat-Anfrage (annehmen/blockieren)
- laufender Anruf im Chat (Beitreten)
- Ordner: Favoriten, Zuletzt, Meeting-Chats, Stumm, eigene Ordner
- Avatare und Presence werden separat geladen

**Nachrichten:**
- Absender, Zeit, Wichtigkeit (hoch/dringend), bearbeitet/gelöscht (mit Rückgängig)
- Erwähnungen (mich/alle/Kanal), Reaktionen mit Anzahl und wer
- Zitat/Antwort, weitergeleitet
- Dateien, Bilder, Videos, GIFs, Link-Vorschau, Adaptive Cards
- Systemereignisse, Anrufzeilen (verpasst, Dauer, Beitreten)
- Sendestatus (sendet, erneuter Versuch, fehlgeschlagen) und „Gesehen“
- „Zuletzt gelesen“-Linie, angeheftet, gespeichert, Erinnerung, Übersetzung

Aktionen auf Nachrichten:
- senden, bearbeiten, löschen, reagieren
- zitieren, weiterleiten, anheften, speichern
- Thread folgen, Link kopieren, ab hier ungelesen
- geplantes Senden, Tippen-Signal senden

**Teams und Kanäle:**
- Team: Name, angeheftet, archiviert, Rolle
- Kanal: ungelesen, stumm, Benachrichtigungsstufe (alle/Erwähnungen/aus), Layout (Posts mit Antworten oder Threads), privat/geteilt
- Posts mit Betreff und Antworten, Ankündigungen, Thread folgen

**Aktivität:**
- Typen: Erwähnung, Tag-Erwähnung, Antwort, Reaktion, verpasster Anruf, Voicemail, zum Team hinzugefügt, App
- Felder: Titel, Vorschau, Kontext („Team › Kanal“), Zeit, ungelesen, Akteur, Sprungziel
- Aktionen: einzeln oder alles als gelesen markieren
- Schnellansichten: Erwähnungen, Gespeichert, Erinnerungen

**Presence und Personen:**
- Status (verfügbar, beschäftigt, nicht stören, gleich zurück, abwesend, offline), Aktivität (im Anruf, präsentiert)
- Statusnotiz mit Ablauf, Abwesenheit, Arbeitsort
- eigenen Status mit Dauer setzen, „benachrichtigen, wenn verfügbar“
- Personensuche, Profilkarte (Vorgesetzte, Arbeitszeit, nächster freier Slot)

**Kalender:**
- Beliebiger Zeitraum: Tag, Arbeitswoche, Woche und Monat sind UI-Entscheidungen
- Felder: Betreff, Zeit, ganztägig, Ort, Organisator, Online-Meeting mit Beitrittslink, Anzeigen als (frei/vorläufig/beschäftigt/abwesend), Serie, Teilnehmende mit Antwort
- Aktionen: zusagen, vorläufig zusagen oder absagen (mit Notiz), neue Zeit vorschlagen, Termine erstellen/bearbeiten/absagen, Meet now
- Weitere Kalender und Frei/Gebucht-Zeiten anderer Personen

**Anrufe und Meetings:**
- Eingehender Anruf: wer, Video ja/nein, Gruppe
- Teilnehmende: Rolle, stumm, Hand gehoben, Spotlight, in der Lobby, Gast, Kamera/Freigabe aktiv
- Sprecheranzeige über Audioquellen (etwa 150 ms Haltezeit)
- Bis zu 9 Videos und 1 Freigabe empfangen
- Kamera an/aus, Bildschirm oder Fenster teilen (Portal), Fernsteuerung anfragen/geben
- Mikro, Geräte, Pegelanzeige, Rauschunterdrückung
- Hand heben, andere stummschalten, Lobby (zulassen, alle zulassen), Personen hinzufügen
- Live-Untertitel, Aufnahme
- 1:1-Anrufe: halten und weiterleiten
- Meeting-Chat ist ein normaler Chat
- Lücken: keine Live-Reaktionen (Emoji) im Meeting gefunden, kein Entfernen von Teilnehmenden

**Suche:** Nachrichten, Gruppenchats, Kanäle, Dateien, Personen, Termine. Filter für Ort, Person, Datum, @mich und Anhang. Suche innerhalb eines Chats. Vorschläge für die Typeahead-Suche.

**Sonstiges:**
- Entwürfe pro Chat (lokal), Postausgang mit Wiederholung bei Offline-Betrieb
- Verbindungsstatus über Push (verbunden/neu verbunden)
- Einstellungen für Benachrichtigungen pro Chat und Kanal

Detaillierte Verhaltensspezifikationen der Qt-Version stehen in `docs/spec/` (z.B. `chat-list-and-header.md`,
`messages-and-composer.md`, `activity-feed.md`, `calendar.md`, `call-and-meeting-window.md`, `meeting-video.md`).

## Erste Entwürfe im Canvas

1. **Workspace:** Rail, Sidebar (Angeheftet/Ungelesen/Zuletzt), zwei Panes im Split (Gruppenchat und Kanal-Thread),
   Markdown-Composer, angedocktes laufendes Meeting, Statusleiste mit Verbindungsstatus und Shortcuts.
2. **Meeting im Workspace:** Bühne mit Bildschirmfreigabe, Filmstreifen, Untertitel, Steuerleiste mit Kürzeln,
   rechts Chat/Teilnehmende/Lobby.
3. **Aktivität, Kalender und Befehlspalette:** Feed mit Filtern neben der Arbeitswoche, darüber die geöffnete Palette.

## Offene Designfragen

- Wie viel Struktur kommt in die Sidebar (Ordner der Engine gegenüber einer festen Gliederung)?
- Brauchen Kanäle eine eigene Navigation (Team-Baum) oder reichen Palette und Angeheftet?
- Wie verhält sich ein Pane, wenn ein Anruf eingeht (Toast, Ersatz für die Mini-Kachel, eigenes Fenster)?
- Soll es ein helles Theme geben?
- Wie dicht sollen Nachrichten sein (gruppierte Absenderzeilen, Avatare nur beim ersten Beitrag)?
