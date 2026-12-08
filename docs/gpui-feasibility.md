# Machbarkeit: GPUI-/gpui-kit-Oberfläche auf der OST-Engine

Stand 2026-12-08 · Fork von RandyNorthrup/ost (Upstream-Stand `5f4047ef`) · Spike in `gpui-spike/`

## Ergebnis

**Technisch machbar.** Die Rust-Engine (`teams-cli`, `src/`) ist frei von Qt. Sie baut eigenständig
und lässt sich im selben Workspace mit gpui-kit 0.13 verbinden. Der Spike zeigt drei Dinge:
tokio-Engine und GPUI-Executor laufen zusammen, gpui-kit-Komponenten rendern, und
Video läuft über GPUIs Bildpfad flüssig mit 30 fps.

Der Aufwand liegt **nicht im Grundgerüst**, sondern in vier Bereichen:

1. Viel Oberfläche nachzubauen: ~150k Zeilen QML
2. Die Qt-gebundene App-Schicht: ~45k Zeilen
3. Das Fehlen eines eingebetteten Chromium (WebEngine)
4. Rich-Text-Bearbeitung und Barrierefreiheit

## Was der Spike geprüft hat

`cargo run --release -p ost-gpui-spike -- --seconds 15 --size 1920x1080`

| Prüfpunkt | Ergebnis |
|---|---|
| Engine ohne Qt bauen (`cargo build --lib -p teams-cli`) | ✅ baut (1m38s, nur Warnungen) |
| gpui-kit 0.13 + Engine in einem Workspace | ✅ Abhängigkeiten lösen sich auf. Doppelte Versionen (ashpd 0.13/0.14, aes 0.8/0.9) sind unkritisch. **Braucht Rust ≥ 1.100** (gpui-pre nutzt `str::trim_prefix`) |
| tokio-Runtime (Engine) ↔ GPUI-Executor | ✅ Eigene Multi-Thread-Runtime, Ergebnisse per `futures::channel::mpsc` an eine GPUI-Entity (`cx.spawn` + `update` + `notify`) |
| Engine-Videopfad (`calling::frames`: publish → listener → latest) in GPUI | ✅ `RenderImage` pro Frame, alte Textur per `window.drop_image` frei |
| 720p @ 30 fps | ✅ 30,2 fps, **0,9 ms** CPU/Frame (RGBA→BGRA + RenderImage), Prozess 15 % CPU |
| 1080p @ 30 fps | ✅ 30,2 fps, **2,3 ms** CPU/Frame, Prozess 25 % CPU (davon ein großer Teil der synthetische Erzeuger) |
| Speicher über 60 s bei 1080p | ✅ RSS konstant 138 MB, kein Leck im Textur-Atlas |
| gpui-kit-Komponenten (Label, Input, Button) | ✅ rendern, Eingabe funktioniert |
| Chatliste über `api::list_chats_data` + Trouter-Push (`event_hub`) | ⚠️ kompiliert und ist verdrahtet, aber **nicht live getestet**, weil keine Anmeldung vorhanden war. Zum Testen: `teams-cli login --device-code`, danach den Spike starten |

Was nicht gemessen wurde: Galerieansicht mit vielen Kacheln gleichzeitig, echte H.264-Frames
(YUV→RGBA über `ost-vfx` mit Feature `video`) und Fractional Scaling/IME unter Wayland.

## Bausteine im Überblick

### Wiederverwendbar, wie sie sind

- **Engine** (`src/`, ~270k Zeilen): Auth, REST/Graph, Trouter-Push, Calling (SRTP/DTLS/ICE, Opus, H.264),
  Kamera/PipeWire/Portale, Videoeffekte (`vfx/`), i18n-Übersetzer, HTML-Sanitizer. Die Engine besitzt keine eigene
  Runtime, das Frontend stellt tokio bereit.
- **Desktop-Systemintegration ohne Qt** (`desktop/src`): Tray (`tray.rs`, ksni), Benachrichtigungen (`notify_bus.rs`, zbus),
  `hfp_calls`, `lock_watch`, `mem_trim`, `launcher_badge`, `ka_sandbox` (QuickJS/seccomp), `teams_link`, `link_gate`,
  `room_*`, `presenting`, `video_effects` und andere. Ein Teil davon greift auf cxx-qt-Typen in `backend.rs` zu und muss leicht entkoppelt werden.
- **Video**: Die Engine liefert Frames in einer Registry (`calling::frames`), mit Listener-Callback aus dem Media-Thread.
  Die Kamera- und Audio-Hardware gehört der Engine, das UI wählt nur die Geräte aus.

### Neu zu bauen

| Bereich | Umfang heute (Qt) | Einschätzung für GPUI |
|---|---|---|
| App-/State-Schicht | `backend.rs` 18k + `backend_qobject.rs` 27k Zeilen. Ein einziges cxx-qt-QObject, ~240 Properties (meist JSON-Strings), ~590 Invokables | **Größter Rust-Brocken.** Empfehlung: in ein UI-neutrales Crate (`ost-app`) mit typisierten Zuständen und Events herauslösen. Davon profitieren beide Frontends, und es wäre upstream-fähig. Vor allem eine Call-Session-Fassade fehlt in der Engine |
| Shell, Chatliste, Timeline, Composer | ~55k QML | Gut abgedeckt durch gpui-kit (`virtual_list`, `message`, `message_scroller`, `bubble`, `sidebar`, `title_bar`, `dock`, `menu`, `dialog`, `notification`, `avatar`, `input`) |
| Nachrichten-HTML | Qt-RichText-Untermenge aus `api::messages::sanitize_html` | Eigener kleiner HTML→StyledText-Renderer (die Untermenge ist klein), oder gpui-kits `text` (Markdown/HTML-Basis) |
| Rich-Text-Composer | `richtext.cpp` (2,1k, QTextDocument) | **Lücke**: gpui-kit hat Text- und Code-Editoren, aber keinen WYSIWYG-Editor. Optionen: eigener Editor oder Markdown-Eingabe mit Vorschau (`api/compose_blocks.rs` existiert) |
| Adaptive Cards | `AdaptiveCard.qml` 0,9k | Neu schreiben, überschaubar |
| Calls/Meetings-UI | ~52k QML (CallWindow allein 6,8k) | Viel Fleißarbeit. Video technisch gelöst (siehe oben). Mehrfenster (Call-Fenster, Compact-Call) bietet GPUI |
| Kalender, Dateien, Einstellungen, Teams/Apps | ~57k QML | Fleißarbeit; gpui-kit hat `time` (Date-Picker), `table`, `form`, `setting` |
| Livestream-Wiedergabe | Qt Multimedia (nur `LiveStreamPlayer`) | GStreamer, Frames über denselben Bildpfad |
| i18n | `qsTr` mit Teams-String-IDs, Übersetzer in Rust | Übersetzer wiederverwendbar. Die Extraktionsskripte (`l10n.py` und andere) parsen QML und müssen angepasst werden |

## Risiken und Blocker (nach Schwere)

1. **Kein eingebettetes Chromium.** Qt WebEngine trägt die Browser-Anmeldung, Teams-Apps/Tabs (mit
   injiziertem `app_host.js`), Loop (Fluid), PowerPoint Live, Immersive Reader und print-to-PDF.
   - *Anmeldung ist lösbar:* über den Device-Code-Flow (Engine: `auth::begin_sign_in`) oder über einen externen Browser
     mit Redirect-Code an `auth::finish_browser_sign_in`.
   - *Loop/Apps/PPT:* **Korrektur:** gpui-kit enthält eine Webview als eigenes Crate `gpui-webview` 0.13
     (früher `gpui-wry`), aus demselben Repo. Sie ist experimentell und nutzt unter Linux WebKitGTK, **funktioniert aber nur unter
     X11/XWayland, nicht unter nativem Wayland**. Auf gpui-pre überdeckt sie GPUI-Overlays; erst mit `gpui-fast`
     werden diese korrekt darüber gezeichnet. Für den vorgesehenen Umfang (Chats, Kanäle, Meetings, Aktivität, Kalender) wird sie nicht gebraucht.
2. **Barrierefreiheit.** Die Qt-Version nutzt ~4,8k `Accessible.*`-Annotationen über AT-SPI. GPUI und gpui-kit binden
   inzwischen AccessKit ein (`accesskit_unix`), der reale Orca-Betrieb ist aber unbelegt. Das muss früh geprüft werden.
3. **Rich-Text-Composer**: siehe oben.
4. **Instabile GPUI-API.** gpui-kit fixiert einen Upstream-Snapshot (`gpui-pre =0.3.16`). Updates bedeuten
   Anpassungsarbeit, und es braucht eine aktuelle Toolchain.
5. **Volumen.** Volle Parität mit der Qt-Version (~150k QML-Zeilen ohne Test-Harness) ist ein Projekt über Monate bis Jahre.
   Ein schlanker Client, der sich auf Chat, Anrufe und Kalender konzentriert, ist deutlich kleiner.
6. **Video-Skalierung**: Die Galerie mit vielen Kacheln ist ungemessen. Der Weg über `RenderImage` kostet eine CPU-Konvertierung
   pro Frame. Falls das nicht reicht, braucht es ein YUV-Textur-Element per Patch an `gpui-pre-wgpu`. `surface()`
   gibt es nur auf macOS.

## Empfohlene nächste Schritte

1. **Risiken zuerst prototypen** (jeweils klein):
   - Orca mit einem gpui-kit-Fenster testen
   - wry-Fenster für eine Loop-Seite neben GPUI öffnen
   - 9 Video-Kacheln mit 360p gleichzeitig darstellen
   - IME und Fractional Scaling unter Wayland prüfen
2. **App-Schicht herauslösen:** Ein `ost-app`-Crate mit Sitzung, Chat-Zustand, Call-Session und typisierten Events, beginnend mit dem
   Chat-Teil. Bei dieser Gelegenheit wird `tui/backend` öffentlich bzw. dorthin verlagert.
3. **Chat-MVP auf GPUI:**
   - Anmeldung (Device-Code)
   - Chatliste und Timeline (HTML-Untermenge)
   - Senden (zunächst ohne Formatierung)
   - Push und Presence
4. Danach 1:1-Anrufe (Audio/Video), danach Meetings und Kalender.

## Spike-Hinweise

- Der Spike ist ein eigenes Workspace-Mitglied `gpui-spike` (`Cargo.toml` `[workspace] members`). Er hängt ohne Features
  an `teams-cli`, also ohne Audio/Video-Hardware und ohne die Systembibliotheken pipewire/v4l.
- Video wird synthetisch über `calling::frames::publish` erzeugt, also genau den Pfad, den der H.264-Decoder im Anruf benutzt.
- Das Modul `tui::backend` der Engine ist privat. Der Spike ruft deshalb `api::list_chats_data`, `event_hub` und `trouter`
  direkt auf.
