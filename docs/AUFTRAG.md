# Auftrag: „Spotify Lite“, eine native Spotify-App für Windows, komplett in Rust

> Ursprünglicher Auftrag. Der damalige Arbeitstitel ist überall durch „Spotify Lite“ ersetzt; sonst ist der Text unverändert.

Du leitest dieses Projekt. Du entwirfst, verteilst kleine Aufgaben an Sub-Agents, führst ihre Ergebnisse zusammen und prüfst sie. Am Ende steht ein Windows-Programm mit eigenem Fenster, voller Mausbedienung, Album-Covern, Lyrics und einer Soundbar, die auf die Musik reagiert. Kein Terminal-Programm, kein Electron, kein Tauri, keine WebView.

Rust ist gesetzt. Stil und RAM sind gleich wichtig: Reißt ein Effekt das RAM-Budget, baust du ihn günstiger, statt ihn zu streichen. Der Funktionsumfang steht dahinter zurück.

Lies zuerst alles bis zum Ende. Liegen `stil-referenz.png` und `stil-farben.png` im Ordner, öffne beide. Sie zeigen den Stil aus Kapitel 3 mit genau diesen Werten gerendert, Maßstab 1,5: das Hauptfenster und die Lyrics-Ansicht mit Farben vom Cover, dazu das geöffnete Farbfeld mit der festen Kombination „Nordsee“.

## 1. Einstellungen

| Was | Wert |
|---|---|
| Arbeitstitel | Spotify Lite |
| Zielsystem | Windows 11, 64 Bit; gebaut und getestet wird auf diesem Rechner. Windows 10 darf laufen, dort bleibt die Soundbar ruhig |
| Sprache der Oberfläche | Deutsch, alle Texte in einer Datei |
| Farben | automatisch vom Cover (Voreinstellung), dazu fertige und eigene Kombinationen |
| Lyrics | an, als abschaltbares Cargo-Feature `lyrics` |
| Durchsicht zum Desktop | 15 %, abschaltbar |
| Mein Hintergrund | Java. Erklär Rust-Eigenheiten kurz, wenn ich etwas entscheiden soll |

**In Version 1:** Einrichtung und Anmeldung, Startseite, Bibliothek (Playlists, Alben, Künstler, Lieblingssongs), Playlist-, Album- und Künstlerseite, Suche, Wiedergabe mit allen üblichen Reglern, Lyrics kompakt und groß, Farbeinstellungen, Warteschlange, Geräteauswahl, Titel liken, eigene Playlists bearbeiten, Medientasten.

**Nicht in Version 1:** Podcasts, Hörbücher, Equalizer, helles Design, Mini-Player, macOS, Linux. Bau nichts davon ungefragt.

## 2. Fakten, Stand 23. Dezember 2026

Vieles hier ist vermutlich neuer als dein Trainingsstand. Verlass dich auf diese Liste und die Quellen in Anhang B, nicht auf dein Gedächtnis.

### Ton: Spotify Soloist

Die Web API gibt keinen Ton aus, sie steuert nur Geräte. Den Ton liefert **Spotify Soloist**: Spotifys eigener Player ohne Fenster, seit Oktober 2026 auch für Windows (x86_64). Unsere App startet ihn als Kindprozess und steuert ihn über seine lokale WebSocket-Schnittstelle.

- Start: `soloist.exe --device-name "Spotify Lite" --ws 127.0.0.1:0 --data-dir <…> --cache-dir <…> --cache-size 512`. Port 0 bedeutet „irgendein freier Port“, er steht danach in `ws.port` im Datenordner.
- Befehle sind JSON mit `"type": "command"` und `"command"`: `play` (optional `uri`), `pause`, `skip_next`, `skip_prev`, `seek` (`position_ms`), `set_volume` (`volume`, 0 bis 100), `set_shuffle`, `set_repeat_context`, `set_repeat_track` (je `enabled`), `add_to_queue` (`uri`), `get_state`, `get_queue` (`limit`), `activate`.
- Ereignisse: `auth_state`, `playback_state`, `playback_changed`, `track_changed`, `position_sync`, `queue_changed`, `volume_changed`, `options_changed`, `context_changed`, `device_changed`, `command_result`, `error`.
- Die Position kommt als Anker (`position_ms`, `timestamp_ms`, `speed`). Rechne dazwischen selbst weiter, frag sie nie im Takt ab.
- Eine Playlist ab einer bestimmten Zeile startest du über die Web API: `PUT /me/player/play` mit `context_uri` und `offset` auf das Soloist-Gerät.
- Die Warteschlange lässt sich nur lesen und ergänzen. Biete kein Umsortieren und kein Löschen an.
- Die Schnittstelle kennt keine Anmeldung. Binde sie nur an `127.0.0.1`.
- Häng den Prozess an ein Windows-Job-Objekt, damit er auch nach einem Absturz mit der App endet.
- Jeder Build läuft 90 Tage nach seinem Baudatum ab und beendet sich dann mit Exit-Code 10. Laut Spotifast nennt `soloist --version` das Baudatum. Weise in der App ab 14 Tagen vorher darauf hin.
- `soloist.exe` darf nicht weitergegeben werden: nicht ins Repo, nicht ins Installationspaket. Die App führt stattdessen durch Download, Schlüssel und Kopplung.

Nimm **kein librespot** und keine privaten Spotify-Schnittstellen. Spotify verweigert librespot seit Ende 2025 bei vielen Konten den Audio-Schlüssel, und dafür gibt es keinen Fix.

### Web API, Stufe „Personal“ (früher Development Mode)

- Nur für eigene, nicht kommerzielle Projekte. Der Besitzer braucht Premium, dazu kommen höchstens fünf weitere Nutzer.
- Anmeldung: Authorization Code mit PKCE, ohne Client Secret. Redirect-URI `http://127.0.0.1:8898/callback`, nicht `localhost`. Das Refresh-Token gehört in die Windows-Anmeldeinformationsverwaltung, nie in eine Datei oder ins Log.
- Diese Daten gibt es für uns nicht: Top-Titel eines Künstlers, Neuerscheinungen, Kategorien, fremde Profile, Empfehlungen, ähnliche Künstler, Audio Features, Audio Analysis. Plane keine Ansicht, die sie braucht.
- Umbenannt: `/playlists/{id}/tracks` heißt jetzt `/playlists/{id}/items`. Speichern, Entfernen und Prüfen läuft über `/me/library` und `/me/library/contains`. Playlists legst du mit `POST /me/playlists` an.
- `GET /search` liefert höchstens 10 Treffer je Abruf. Lade mit `offset` nach.
- Sammelabrufe mit mehreren IDs (`GET /tracks`, `GET /albums`, `GET /artists`) gehen seit Dezember 2026 wieder. Spar damit Anfragen.
- Playlists, die Spotify selbst erstellt, etwa „Dein Mix der Woche“, liefert die API nicht. Zeig dafür einen Hinweis mit dem Link „In Spotify öffnen“, keine Fehlermeldung.
- Bei Status 429 gilt `Retry-After`. Leg Antworten auf der Platte ab und frag nichts doppelt.

### Pegel für die Soundbar

Soloist liefert keine Audiodaten. Hol den Pegel über WASAPI Process Loopback, und zwar nur vom Soloist-Prozess: Crate `wasapi`, `AudioClient::new_application_loopback_client(pid, true)`. Offiziell geht das ab Windows-Build 20348, also ab Windows 11.

**Falle:** Der Mitschnitt liegt hinter Soloists Lautstärkeregler. Bei 40 % fehlen schon 30 dB, die Soundbar stünde still. Rechne die Lautstärke zuerst heraus: Zwischen 100 und 10 % sind es 0,5 dB je Prozentpunkt. Speichere nie Audio, nur den Pegel.

### Lyrics: LRCLIB

`GET https://lrclib.net/api/get` mit `track_name`, `artist_name`, `album_name` und `duration` in Sekunden (Toleranz 2). Kein Schlüssel nötig, aber sende einen `User-Agent` mit App-Name und Version. `syncedLyrics` enthält LRC mit Zeitstempeln je Zeile, `plainLyrics` reinen Text, `instrumental` ist ein Schalter. Findet `get` nichts, versuch einmal `/api/search`. Merk dir Ergebnisse auf der Platte: ein „nicht gefunden“ für 7 Tage, einen Netzfehler nie.

### Nur privat

Die App bleibt auf meinem Rechner. Spotifys Entwicklerregeln (Fassung ab 7. Januar 2027) verbieten unter anderem Songtexte aus fremden Quellen und Apps, die das Kernerlebnis von Spotify nachbauen, und sie verlangen ein sichtbar eigenes Aussehen. Leg deshalb kein öffentliches Repo an und veröffentliche keinen Build. Kein Spotify-Grün, keine Spotify-Schrift, kein App-Icon mit Kreis und Wellen, kein Name, der mit „Spot“ beginnt.

### Technische Referenz

[Spotifast](https://github.com/crmne/spotifast) (MIT-Lizenz) nutzt denselben Unterbau: egui, OpenGL, Soloist, Mitschnitt unter Windows. Lies dort nach, wie Start, Kopplung und Mitschnitt gelöst sind, bevor du es neu erfindest. Übernimmst du Code, nenn ihn mit Lizenz in `THIRD_PARTY.md`. Das Aussehen übernimmst du nicht.

## 3. Stil

Dieses Kapitel ist der Kern des Auftrags. Leg es wörtlich als `docs/STYLE.md` ab. Jeder Sub-Agent, der etwas Sichtbares baut, liest es.

### Die Idee

Das Fenster ist eine Scheibe aus dunklem Rauchglas. Dahinter brennt genau eine Lampe: das Cover des laufenden Titels, oder eine Farbkombination, die ich selbst einstelle. Die Musik bewegt das Licht und die Soundbar. Alles, was man liest oder anklickt, bleibt ruhig.

1. **Ein Licht.** Jede Farbe außer Weiß und Schwarz kommt aus einer einzigen Quelle: dem aktuellen Cover oder der eingestellten Kombination.
2. **Glas ist Material, keine Deko.** Es gibt vier Scheiben: Bibliothek, Inhalt, „Läuft gerade“ und Player. Titel, Cover und Texte liegen direkt darauf, ohne eigene Karten, Rahmen oder Schatten.
3. **Ein Effekt zum Merken.** Das ist die Soundbar. Alles andere nimmt sich zurück.

### Aufbau

Die Grundordnung kennt man von Spotify, damit man sich sofort zurechtfindet. Eigenständig wird die App durch Glas, Licht und Soundbar.

```
┌──────────────────────────────────────────────────────────────────┐
│ ‹ ›               [ Titel, Künstler, Alben ]              – □ ×  │ 52
│ ┌────────────┐ ┌──────────────────────────────┐ ┌──────────────┐ │
│ │ Bibliothek │ │ Inhalt                       │ │ Läuft gerade │ │
│ │ 256        │ │ flexibel, mindestens 420     │ │ 304          │ │
│ └────────────┘ └──────────────────────────────┘ └──────────────┘ │
│ ━━━━━━━━━━━━━━━━━━━┿──────────────────────────────────────────── │ Soundbar
│ Cover, Titel       1:18  Zufall ⏮ ⏸ ⏭ Wdh.  3:42       Symbole  │ 84
└──────────────────────────────────────────────────────────────────┘
```

- Maße in Punkten bei 1280 × 800: Rand und Abstand 8, über dem Player 14 (Platz für die Welle), Scheibenradius 10, Zeilenhöhe 52 in Listen und 56 in der Bibliothek.
- Kleinstes Fenster 940 × 600. Unter 1100 Breite wird „Läuft gerade“ zum Einblendfenster, unter 1000 schrumpft die Bibliothek auf 72 und zeigt nur noch Cover.
- Abstände nur aus 4, 8, 12, 16, 24, 32, 48. Text steht linksbündig.
- Listen laufen am Scheibenrand aus, indem die Deckkraft der Zeilen auf den letzten 40 Punkten auf 0 sinkt. Kein aufgemalter Verlauf, der passt nie zum Glas.
- Eigene Titelleiste im Fenster. Ziehen, Doppelklick zum Maximieren, Andocken am Bildschirmrand und Win+Pfeiltasten müssen funktionieren. Klappt das nicht sauber, nimm die dunkle Windows-Titelleiste.

### Farbe

Ohne weiteres Zutun passt sich die App bei jedem Titel an das Cover an. Verkleinere es dafür auf 64 × 64 und gruppiere die Farben in OKLab (k-Means, 5 Gruppen). Daraus entstehen:

| Rolle | Herkunft | Grenzen in OKLCH |
|---|---|---|
| Grundton | dunkelste große Gruppe | L 0,17, C höchstens 0,03 |
| Licht 1, 2, 3 | drei Gruppen mit dem größten Produkt aus Anteil und Buntheit | L 0,36 bis 0,46, C höchstens 0,12 |
| Akzent | Farbton der buntesten Gruppe | L 0,82, C 0,05 bis 0,12 |
| Schrift | fest | `#F3F4F2` |

- Liegt eine Farbe außerhalb von sRGB, senk C, bis sie passt.
- Hat das Cover weniger als drei Farben, variiere die Helligkeit. Erfinde keine Farbtöne. Bei grauen Covern ist der Akzent gleich der Schriftfarbe, ohne Cover ist der Grundton `#191414`.
- Der Akzent erscheint nur hier: gespielter Teil der Soundbar, Nummer und Name des laufenden Titels, eingeschaltete Symbole, Fokusrahmen. Der große Play-Knopf ist hell mit dunklem Symbol.
- Farbe ist nie das einzige Zeichen: Der laufende Titel ist zusätzlich halbfett, eingeschaltete Symbole sind gefüllt.
- Es gibt zwei Textstufen: 100 % und 72 %. Mit den Grenzen oben hält auch die schwächere auf jeder Scheibe und in jedem Zustand mindestens 4,5:1. 50 % ist nur für inaktive Lyrics-Zeilen erlaubt, 45 % nur für Deaktiviertes.
- Direkt auf dem Lichtfeld, etwa in der Titelleiste, steht Text immer mit 100 %.
- Flächen: Hover Weiß 7 %, ausgewählt 9 %, gedrückt 12 %. Eingabefelder Schwarz 28 %.
- Fehler bekommen keine eigene Farbe, Symbol und klarer Text genügen.

### Farben einstellen

Das Palette-Symbol in der Titelleiste öffnet das Farbfeld, 320 breit, oben rechts. Vorlage ist `stil-farben.png`. Es hat zwei Modi:

- **Vom Cover** (Voreinstellung): Licht und Akzent folgen jedem Titel. Das Feld zeigt die vier aktuellen Farben und einen Regler „Intensität“ von grau bis zur vollen erlaubten Buntheit.
- **Eigene:** Eine feste Kombination, die beim Titelwechsel stehen bleibt. Oben stehen die fertigen Kombinationen als kleine Fenster mit Lichtfeld und Soundbar, darunter die vier Farben Licht 1, Licht 2, Licht 3 und Akzent. Ein Klick wählt eine davon aus, die Streifen „Farbton“ und „Sättigung“ ändern sie.

Dazu gehört:

- Der Akzent lässt sich auch bei festem Licht auf „Vom Cover“ stellen.
- „Vom Cover übernehmen“ kopiert die Farben des laufenden Titels als Startpunkt für eine eigene Kombination.
- „Speichern“ legt sie unter einem Namen hinter den fertigen ab. Rechtsklick darauf: Umbenennen, Löschen.
- Jede Änderung wirkt sofort auf das ganze Fenster und übersteht einen Neustart.
- Die Griffe der Streifen sehen aus wie der Abspielkopf. Pfeiltasten bewegen sie, der Screenreader liest den Wert vor.

Farbton ist der OKLCH-Winkel, Sättigung ein Anteil der größten Buntheit, die sRGB bei diesem Farbton hergibt (höchstens C 0,12). Die Helligkeit ist je Rolle fest: Licht 1 0,45, Licht 2 0,46, Licht 3 0,37, Akzent 0,82. Der Grundton übernimmt den Farbton von Licht 1 mit L 0,17 und 30 % seiner Buntheit, höchstens C 0,03. Bei Sättigung 0 ist der Akzent die Schriftfarbe. Die Streifen zeigen nur Farben, die so auch erscheinen. Dadurch bleibt jede einstellbare Kombination lesbar: Über alle Farbtöne gerechnet hält die schwächere Textstufe mindestens 4,6:1.

| Fertige Kombination (Farbton / Sättigung in %) | Licht 1 | Licht 2 | Licht 3 | Akzent |
|---|---|---|---|---|
| Nachtfahrt | 212 / 95 | 64 / 95 | 34 / 85 | 70 / 95 |
| Glut | 14 / 85 | 36 / 95 | 68 / 70 | 52 / 90 |
| Moos | 160 / 55 | 98 / 50 | 150 / 55 | 128 / 60 |
| Nordsee | 240 / 60 | 200 / 60 | 262 / 45 | 215 / 55 |
| Beere | 352 / 75 | 20 / 60 | 325 / 60 | 5 / 75 |
| Rauch | 0 / 0 | 0 / 0 | 0 / 0 | Schriftfarbe |

### Glas

Anhang A enthält den fertigen Shader. Er läuft in egui 0.38 über OpenGL (unter Linux getestet, unter Windows noch nicht). Übernimm ihn als Ausgangspunkt.

- **Lichtfeld:** drei weiche Farbflecken über dem Grundton. Sie wandern langsam (Umlauf rund eine Minute), verschieben sich mit der Maus um höchstens 1,5 % und werden mit der Lautheit bis zu 14 % heller.
- **Scheibe:** lässt 35 % des Lichts durch, die große Lyrics-Scheibe 50 %. An der Kante wird sie auf 10 Punkten etwas heller, oben sitzt eine feine helle Linie.
- **Mauslicht:** Der Zeiger ist eine zweite, kleine Lampe. Er lässt nur Glaskanten im Umkreis von rund 90 Punkten aufleuchten, nie die Fläche. Ohne Fensterfokus ist es aus.
- **Kein Backdrop-Blur:** Das Lichtfeld ist schon weich. Ein Weichzeichner würde nichts verändern und nur Speicher kosten.
- **Menüs, Tooltips und Farbfeld:** deckend, Grundton auf L 0,20 angehoben, Radius 8, ein weicher Schatten. Nur sie haben Schatten.
- **Durchsicht:** Windows-Acrylic über `window-vibrancy`, 15 % im Lichtfeld, durch die Scheiben entsprechend weniger. Ruckelt das Fenster dabei, lass es weg. Das Glas funktioniert auch ohne.

### Soundbar, das Markenzeichen

Die Soundbar ist der Fortschrittsbalken und zugleich die Oberkante der Player-Scheibe, über die ganze Fensterbreite. Stell sie dir als gespannten Faden vor, die am Abspielkopf gezupft wird. Jeder Schlag hebt sie dort an, die Welle läuft nach links und rechts und verebbt. Links vom Abspielkopf leuchtet sie im Akzent, rechts davon ist sie grau.

```
db    = RMS über 10 ms in dBFS, Soloists Lautstärke herausgerechnet
fast  = folgt db: 5 ms Anstieg, 90 ms Abfall
slow  = folgt db: 600 ms
laut  = clamp((slow + 42) / 34, 0, 1)
ziel  = laut · clamp((fast − slow) / 8, −1, 1) · (0,4 + 0,6 · Lautstärke 0..1)
h     = Feder auf ziel: Steifigkeit 900, Dämpfung 36        (das ist der Bounce)
y(x)  = 11 Punkte · h(vor d/480 Sekunden) · e^(−d/280),     d = |x − Abspielkopf|
```

`h` wird 60-mal pro Sekunde in einen Puffer mit 96 Werten geschrieben und vor dem Zeichnen zweimal mit [1 2 1]/4 geglättet. Diese vier Kunstsignale sind deine Unit-Tests, die Sollwerte sind so gemessen (Hub = Abstand zwischen 5. und 95. Perzentil):

| Signal | Mittlerer Pegel | Hub in Punkten |
|---|---|---|
| Pop: 55-Hz-Schlag alle 0,5 s (klingt in 120 ms ab) und Rauschen auf jedem zweiten Schlag, über einem leisen Dauerakkord, leicht übersteuert | −10 dBFS | 7 bis 10 |
| Gitarre: Zupftöne um 200 bis 300 Hz (klingen in 300 ms ab), rund 4 pro Sekunde, unregelmäßig | −25 dBFS | 5 bis 8 |
| Streicher: vier Dauertöne, die alle 7 s an- und abschwellen | −28 dBFS | unter 3 |
| Dieselben Streicher, fast unhörbar | −54 dBFS | 0 |

- Bei 20 % Lautstärke ist der Hub etwa halb so groß, stumm ist er 0.
- Die Linie ist 3 Punkte stark, bei Hover 5. Der Abspielkopf ist ein heller Strich, 3 × 14, kein Kreis.
- Die Trefferfläche ist 20 Punkte hoch. Hover zeigt die Zeit an der Mausposition, Klick springt, Ziehen springt erst beim Loslassen, das Mausrad springt um 5 s.
- Bei Pause und beim Ziehen beruhigt sich die Linie in 400 ms zu einer geraden Linie.
- Außer Soundbar und Lichtfeld reagiert nichts auf die Musik.

### Lyrics

- **Kompakt** stehen sie in „Läuft gerade“. **Groß** öffnen sie sich über das Mikrofon-Symbol oder `L`: Inhalt und „Läuft gerade“ verschmelzen dann zu einer Scheibe.
- Die aktive Zeile hat 100 %, alle anderen 50 %, oben und unten laufen sie aus. Sie steht bei 40 % der Höhe, linksbündig.
- Animiert werden nur Deckkraft und Position, nie die Schriftgröße. Sonst springt der Umbruch, und der Schrift-Atlas wächst im RAM.
- Ein Klick auf eine Zeile springt dorthin. Scrollt man selbst, pausiert das Mitlaufen, und der Knopf „Zur aktuellen Zeile“ holt es zurück.
- Ohne Zeitstempel ist es ruhiger Text zum Scrollen. Wort für Wort gibt LRCLIB nicht her, täusch es nicht vor.
- Fehlt der Text, steht dort: „Für diesen Titel gibt es bei LRCLIB keinen Text.“ Die Quelle steht immer klein dabei.

### Cover

Cover werden nie beschnitten, weichgezeichnet, verzerrt, animiert oder überdeckt. Das verlangen Spotifys Gestaltungsregeln, und es sieht besser aus. Radius 4, ab 100 Punkten Kantenlänge 8. Der Play-Knopf erscheint bei Hover in der Nummernspalte oder neben dem Titel, nicht auf dem Cover. „Läuft gerade“ zeigt unten das unveränderte weiße Spotify-Logo (mindestens 70 px breit; in den Referenzbildern fehlt es) und den Link „In Spotify öffnen“.

### Schrift

Segoe UI Variable, die Systemschrift von Windows 11: muss nicht mitgeliefert werden, deckt Latein, Griechisch und Kyrillisch ab und wirkt nativ. Lade `C:\Windows\Fonts\SegUIVar.ttf` und stell Gewicht und optische Größe über die Achsen `wght` und `opsz` ein. Ersatz unter Windows 10: `segoeui.ttf` und `seguisb.ttf`.

| Größe / Zeile | Gewicht | Wofür |
|---|---|---|
| 40 / 44 | 600 | Seitentitel |
| 34 / 44 | 600 | Lyrics groß |
| 20 / 26 | 600 | Titel in „Läuft gerade“, Abschnitte |
| 19 / 28 | 600 | Lyrics kompakt |
| 16 / 24 | 600 | Scheibentitel |
| 14 / 20 | 400 | Titel, Menüs, Knöpfe |
| 13 / 18 | 400 | zweite Zeile |
| 12 / 16 | 400 | Zeiten, Quellenangaben |

Andere Größen gibt es nicht. Ziffern in Zeiten müssen gleich breit stehen, sonst zittert die Anzeige. Symbole: Phosphor über `egui-phosphor`, „regular“ für aus, „fill“ für an.

### Bewegung

| Auslöser | Was passiert | Dauer |
|---|---|---|
| Neuer Titel, Farben vom Cover | Die neue Farbe breitet sich vom Cover im Player über das Fenster aus | 900 ms, sanft auslaufend |
| Farbe von Hand geändert | Das ganze Fenster blendet direkt um | 250 ms |
| Maus bewegt sich | Mauslicht folgt mit 80 ms, das Lichtfeld mit 600 ms Verzögerung | laufend |
| Zeile unter der Maus | Fläche erscheint, verschwindet | 90 ms, 160 ms |
| Scheibe öffnet sich | gleitet 24 Punkte ein | Feder, rund 260 ms |
| Neue Lyrics-Zeile | wird hell, die Spalte rückt nach | 220 ms, Feder 350 ms |

Listen erscheinen ohne Einblendung. Sind in Windows die Animationseffekte aus, stehen Lichtfeld und Soundbar still. Sind die Transparenzeffekte aus, entfällt die Durchsicht.

### Bedienung

- **Klick** markiert, **Doppelklick** spielt, Strg und Umschalt wählen mehrere Zeilen.
- **Rechtsklick:** Abspielen, Zur Warteschlange, Zu Playlist hinzufügen, Zum Album, Zum Künstler, Link kopieren, In Spotify öffnen.
- **Ziehen:** Titel auf eine Playlist in der Bibliothek.
- **Mausrad** über dem Lautstärkeregler ändert um 5 %. **Maustasten 4 und 5** gehen zurück und vor.
- **Tasten:** Leertaste Play und Pause, Strg+←/→ Titel zurück und vor, Strg+K Suche, L Lyrics, Q Warteschlange, M stumm, Esc schließt. In Textfeldern gelten sie nicht.
- Gekürzte Titel zeigen beim Darüberfahren den vollen Text.
- Alles ist auch mit Tab erreichbar, mit sichtbarem Fokusrahmen. AccessKit bleibt eingeschaltet.
- Jede Aktion antwortet sofort. Lehnt Spotify sie ab, springt die Anzeige zurück und sagt, warum.

### Texte in der Oberfläche

Kurz, konkret, in normaler Satzschreibung. Knöpfe sagen, was passiert: „Abspielen“, „Zur Warteschlange“. Fehler nennen Ursache und nächsten Schritt: „Spotify antwortet nicht. Neuer Versuch in 12 Sekunden.“ Keine Begrüßung, keine Werbesprache, keine Emojis, keine Ausrufezeichen.

### So nicht

| KI-Einheitslook | Stattdessen |
|---|---|
| Violett-blaue Verläufe, Neonränder | Farben vom Cover oder aus der Kombination, immer durch die Grenzwerte gedämpft |
| Alles ist eine Karte mit gleichem Radius, Rahmen und Schatten | vier Scheiben, Inhalt liegt direkt darauf |
| Equalizer-Balken, pulsierende Knöpfe, tanzende Cover | eine Welle in der Soundbar |
| Zentrierte Riesentitel, Etiketten in GROSSBUCHSTABEN | linksbündig, normale Schreibung |
| Angaben wie „Playlist • 24 Titel • 2026“ | höchstens zwei Angaben, mit Komma oder in eigener Spalte |
| Alles wächst bei Hover, Listen flattern gestaffelt ein | nur die Fläche ändert sich |
| Schimmernde Platzhalter | Gespeichertes sofort zeigen, sonst ruhige Flächen |
| egui im Auslieferungszustand | jedes sichtbare Bauteil selbst gezeichnet |

## 4. Technik

Diese Versionen lösen gemeinsam auf (geprüft am 23.12.2026):

| Zweck | Crate |
|---|---|
| Fenster, Zeichnen | `eframe` 0.38 ohne Standard-Features, mit `glow`, `accesskit`, `clipboard`, `links`; Shader über `egui_glow::CallbackFn` |
| Netz | `tokio` mit 2 Threads, `reqwest` 0.13 mit `native-tls` (nutzt das TLS von Windows) |
| Soloist | `tokio-tungstenite` 0.30 ohne TLS |
| Pegel | `wasapi` 0.28 |
| Cover | `image` 0.25, nur `jpeg` und `webp` |
| Symbole, Ersatzschriften | `egui-phosphor` 0.15, `memmap2` 0.9 |
| Anmeldedaten | `keyring` 4.2 |
| Medientasten | `souvlaki` 0.9 |
| Durchsicht | `window-vibrancy` 0.9 |

egui, weil es eigene Shader zulässt, wenig mitbringt und Spotifast denselben Weg schon auf Windows geht. Dein Wissen über egui ist wahrscheinlich älter als 0.38: `App::ui` ersetzt `App::update`, Screenshots laufen über `ViewportCommand::Screenshot(ScreenshotCallback::new(…))`. Lies im Zweifel die Quellen in `~/.cargo/registry`, statt zu raten.

```
app/              Fenster, Zustand, Zusammenbau
crates/core/      Typen, Befehle, Ereignisse, Stilkonstanten: der Vertrag
crates/engine/    Soloist: Prozess, WebSocket, Ablaufdatum
crates/api/       Web API: Anmeldung, Endpunkte, Zwischenspeicher
crates/levels/    Mitschnitt und Pegelformel
crates/lyrics/    LRCLIB und LRC-Parser
crates/artwork/   Cover, Zwischenspeicher, Palette
crates/glass/     Shader, Farbwechsel, Verlaufspuffer
crates/ui/        Bauteile und Ansichten, eine Datei je Ansicht
```

- Jedes Crate kennt nur `core`, `app` verbindet sie. Der UI-Thread besitzt den Zustand. Hintergrundaufgaben schicken Ereignisse über einen Kanal und rufen `request_repaint` auf. Im UI-Thread blockiert nichts.
- **Farben an einer Stelle:** Eine reine Funktion in `core`, `resolve_palette(&ColorSettings, Option<&Palette>) -> Palette`, entscheidet zwischen Cover und eigener Kombination. Shader und Bauteile kennen nur das Ergebnis. Gespeichert wird in `%APPDATA%\Spotify Lite\settings.json`.
- **Demo-Modus zuerst:** `spotify-lite --demo` startet ohne Konto, mit Beispielbibliothek, erzeugten Covern und künstlichem Pegel. `spotify-lite --demo --shot <ansicht> <datei.png>` rendert eine Ansicht zu einem festen Zeitpunkt und beendet sich, mit `--farben <name>` in einer festen Kombination. Damit arbeiten alle UI-Pakete und der Stilprüfer.
- Release: `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = true`, kein Konsolenfenster.

## 5. RAM

Ziel für den App-Prozess: die in S1 gemessene Basis plus höchstens 45 MB, insgesamt unter 120 MB. Liegt schon die Basis über 75 MB, zeig mir die Zahlen, bevor du weiterbaust.

| Posten | Budget | Wie |
|---|---|---|
| Cover | 24 MB | LRU; in Anzeigegröße dekodieren, Pixel nach dem Upload freigeben, nie das 640er-Bild für eine 40-Punkte-Zeile laden |
| Bibliothek und Listen | 8 MB | nur sichtbare Zeilen zeichnen, IDs als 16 Byte, Texte als `Box<str>` |
| Netz und Laufzeit | 8 MB | ein HTTP-Client, eine Laufzeitumgebung |
| Schrift | 5 MB | Systemschrift; Ersatzschriften für Chinesisch, Japanisch und Koreanisch erst bei Bedarf per `memmap2` |

- Auf Rechnern ohne eigene Grafikkarte liegen Texturen im normalen RAM. Das Cover-Budget gilt deshalb auch für die GPU.
- Gezeichnet wird nur, wenn sich etwas ändert: 60 Bilder pro Sekunde, solange Musik läuft und das Fenster sichtbar ist, 30 ohne Fokus, 0 bei Pause (solange die Maus ruht), minimiert oder verdeckt. Bei Pause bleibt auch das Lichtfeld stehen.
- Auf 4K oder schwacher Grafik rechnest du `field()` in eine Textur mit einem Achtel der Fenstergröße und tastest sie ab.
- **Messen:** Release-Build, privater Arbeitssatz, App und Soloist getrennt. `Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | Where-Object Name -match 'spotify-lite|soloist' | Select-Object Name, WorkingSetPrivate`. Dieser Weg funktioniert auch auf deutschem Windows, wo die üblichen Leistungsindikatoren andere Namen haben.
- **Szenario:** drei Playlists mit mehr als 500 Titeln bis zum Ende scrollen, zehn Titelwechsel, Lyrics auf und zu, dann 30 Minuten Musik. In den letzten 20 Minuten darf der Wert um höchstens 5 MB wachsen.
- Wie viel Soloist selbst braucht, steht in keiner Dokumentation. S2 misst es. Vergleiche am Ende App plus Soloist mit der offiziellen Spotify-App auf demselben Rechner.

## 6. Sub-Agents

Verteil die Arbeit auf Sub-Agents, sobald Aufgaben unabhängig sind. In Claude Code heißt das Werkzeug `Agent`, mehrere Aufrufe in einer Nachricht laufen parallel. Hast du kein solches Werkzeug, arbeite die Pakete in derselben Reihenfolge selbst ab.

**Regeln**

1. **Klein schneiden.** Ein Paket hat ein Ergebnis, das sich mit einem Befehl prüfen lässt, Richtwert bis 400 Zeilen. Wird es größer, teile es.
2. **Vertrag zuerst.** Typen, Befehle, Ereignisse und Stilkonstanten schreibst du selbst in `core` und committest sie auf den Standardbranch, bevor eine Welle startet. Während der Welle ändern sie sich nicht.
3. **Eigene Dateien.** Jedes Paket nennt die Dateien, die es ändern darf. `Cargo.toml` und `Cargo.lock` änderst nur du.
4. **Höchstens vier gleichzeitig,** Rust-Builds lasten den Rechner aus. Jedes Paket bekommt einen eigenen Git-Worktree, alle teilen sich ein `CARGO_TARGET_DIR`, gebaut wird nur das eigene Crate (`cargo check -p <crate>`).
5. **Vollständig beauftragen.** Sub-Agents kennen dieses Gespräch nicht. Nutze die Vorlage unten.
6. **Nicht abgeben:** Entwurf, Vertrag, Zusammenführen und den Kontakt zu mir.
7. **Selbst prüfen.** Ein Paket ist fertig, wenn du `cargo fmt --check`, `cargo clippy -- -D warnings`, die Tests und bei Sichtbarem den Screenshot gesehen hast. Scheitert es zweimal, übernimmst du es.
8. Für Parser, Fixtures und Tests reicht ein kleineres Modell. `glass`, B1, B7 und C1 bekommen das stärkste.

**Vorlage für jeden Auftrag**

```
ZIEL          Ein Satz: Was gibt es danach, das es jetzt nicht gibt?
KONTEXT       Projekt in drei Sätzen. Lies docs/CONTRACTS.md, bei Sichtbarem docs/STYLE.md und die Referenzbilder.
DEINE DATEIEN Nur diese darfst du anlegen oder ändern.
SCHNITTSTELLE Typen und Funktionen wörtlich aus core.
FALLEN        Was hier bekanntermaßen schiefgeht (aus Kapitel 2).
NICHT TUN     Keine neuen Abhängigkeiten, keine Änderungen am Vertrag. Fehlt etwas, melde es.
FERTIG, WENN  Befehl und erwartetes Ergebnis.
RÜCKGABE      Höchstens 15 Zeilen: was geht, was offen ist, Messwerte, Abweichungen.
```

**Welle 0: Erkunden.** Wegwerf-Code in `spikes/`. Das Ergebnis ist ein Messwert, kein Code.

| Paket | Auftrag | Ergebnis |
|---|---|---|
| S1 | Rahmenloses Fenster mit dem Shader aus Anhang A auf diesem Rechner; Acrylic testen; RAM mit `glow` und zum Vergleich ein leeres Fenster mit `wgpu` | Messwerte, Screenshot, Empfehlung |
| S2 | Soloist starten, verbinden, abspielen, springen; RAM nach 5 Minuten | alle Ereignisse als JSON in `fixtures/`, Messwert |
| S3 | Pegel von Soloist bei 100, 40 und 10 % Lautstärke lesen | bereinigter Pegel weicht höchstens 1 dB ab |
| S4 | jeden geplanten Endpunkt einmal echt aufrufen | `docs/API_STATUS.md`, Beispielantworten ohne persönliche Daten |

**Welle 1: Bausteine.** Je ein eigener Bereich, keine Überschneidung.

| Paket | Auftrag | Fertig, wenn |
|---|---|---|
| A1 | `engine`: starten, verbinden, Ereignisse übersetzen, neu starten nach 2, 10 und 30 s | Tests gegen einen nachgebauten Server mit den Fixtures bestehen |
| A2 | `api`: Anmeldung, Token erneuern und sicher ablegen | Neustart ohne erneute Anmeldung, kein Token im Log |
| A3 | `api`: Endpunkte, Blättern, 429, Plattenspeicher | Tests für leere, kaputte und gedrosselte Antworten |
| A4 | `levels`: Mitschnitt, Lautstärke herausrechnen, Formel | die vier Kunstsignale treffen die Sollwerte |
| A5 | `lyrics`: LRCLIB, LRC-Parser, aktive Zeile finden | Tests mit mehreren Zeitstempeln je Zeile, Offset und Leerzeilen |
| A6 | `artwork`: Laden, Verkleinern, LRU, Palette | 500 Cover nacheinander bleiben im Budget; Schwarz, Weiß, Grau und Neon ergeben gültige Paletten |
| A7 | `glass`: Shader, Farbwechsel (vom Cover aus und direkt), Verlaufspuffer | Demofenster entspricht `stil-referenz.png` |

**Welle 2: Oberfläche im Demo-Modus.** Je eine Datei in `ui`. B1 läuft allein vorweg.

| Paket | Auftrag |
|---|---|
| B1 | Bauteile: Zeile, Knopf, Regler, Menü, Tooltip, Scrollfläche |
| B2 | Rahmen: Titelleiste, Scheiben, Breitenstufen, Navigation |
| B3 | Bibliothek mit Filter und Ablageziel |
| B4 | Playlist, Album, Lieblingssongs |
| B5 | Startseite (zuletzt gehört, deine Künstler, deine Titel) und Künstlerseite |
| B6 | Suche |
| B7 | Player und Soundbar |
| B8 | „Läuft gerade“ und Lyrics groß |
| B9 | Warteschlange und Geräte |
| B10 | Einrichtung in drei Schritten, Fehler, leere Zustände |
| B11 | Farbfeld: beide Modi, fertige und gespeicherte Kombinationen, Streifen |

Fertig ist ein Paket, wenn Normal, Hover, ausgewählt, spielend, leer, ladend und Fehler je einen Screenshot haben und alles per Tastatur erreichbar ist.

**Welle 3: Prüfen.** Frische Sub-Agents, die nichts davon gebaut haben.

| Paket | Auftrag |
|---|---|
| C1 | Stil: bekommt nur Screenshots, `docs/STYLE.md` und die Referenzbilder. Nennt jede Abweichung mit Stelle, besonders aus „So nicht“. Prüft Farben vom Cover und alle sechs Kombinationen |
| C2 | RAM und CPU: fährt das Szenario aus Kapitel 5 |
| C3 | Bedienung: Maus, Tastatur, 100, 150 und 200 % Skalierung, kleinstes Fenster, sehr lange Titel, japanische Titel, Emojis |
| C4 | Code: `unwrap` bei Netz und Dateien, Blockaden im UI-Thread, Geheimnisse im Log |

## 7. Ablauf

**Phase 0: Klären.** Frag mich einmal gesammelt nach allem, was nur ich erledigen kann, jeweils mit Anleitung Schritt für Schritt:
1. Habe ich Spotify Premium? Ohne geht weder die Web API noch die Einrichtung von Soloist.
2. App im Spotify-Dashboard anlegen, Redirect-URI eintragen, dir die Client ID geben.
3. Soloist herunterladen, den Schlüssel mit `soloist.exe setup-api-key` selbst eingeben und das Gerät einmal in der Spotify-App im selben Netzwerk auswählen, am einfachsten in der Desktop-App auf diesem Rechner. Der Schlüssel gehört nie in den Chat.
4. Rust und die Visual Studio Build Tools installieren, falls sie fehlen.

Starte S1 sofort, das braucht kein Konto. S2 bis S4 folgen nach der Einrichtung. **Halt:** Zeig mir Messwerte, Screenshot und deine Empfehlung, und warte auf mein Okay.

**Phase 1: Fundament.** Lokales Git-Repo, `docs/STYLE.md`, `docs/CONTRACTS.md`, `core`, Demo-Modus, Welle 1.

**Phase 2: Oberfläche.** Welle 2 im Demo-Modus. **Halt:** Zeig mir fünf Screenshots, davon einen mit einer eigenen Farbkombination, und den Befehl, mit dem ich die Demo selbst starte. Warte auf mein Okay zum Stil.

**Phase 3: Verbinden.** Echtes Konto, echte Musik, echte Fehler.

**Phase 4: Prüfen und bauen.** Welle 3, Nachbesserung, Release-Build, Abschlussbericht mit den gemessenen Werten.

Führ `docs/STATUS.md` mit: was fertig ist, was läuft, welche Entscheidung warum fiel. Damit kannst du nach einer Unterbrechung weiterarbeiten. Nach jeder Phase bekomme ich höchstens fünf Zeilen: was geht, RAM-Wert, was offen ist.

Behaupte nie, etwas funktioniere, wenn du es nicht ausgeführt hast. Weicht die Wirklichkeit von Kapitel 2 ab, gilt die Wirklichkeit: Trag es in `docs/API_STATUS.md` ein und sag es mir.

## 8. Fertig, wenn

- [ ] der Release-Build unter Windows 11 ohne Konsolenfenster startet
- [ ] Anmelden, Suchen, Abspielen, Springen, Lautstärke, Liken und Warteschlange mit meinem Konto laufen
- [ ] die Soundbar bei 100 % und bei 20 % Lautstärke reagiert und bei Pause gerade steht
- [ ] die Lyrics höchstens 200 ms neben der Musik liegen
- [ ] die Kontrastregeln bei 20 Testcovern (auch Weiß, Schwarz und Neon) und bei allen sechs Kombinationen halten
- [ ] sich die Farben im Modus „Vom Cover“ mit jedem Titel ändern, eine eigene Kombination stehen bleibt und beides einen Neustart übersteht
- [ ] das RAM-Ziel nach dem Szenario aus Kapitel 5 eingehalten ist
- [ ] bei Pause nichts gezeichnet wird und die CPU-Last unter 0,5 % liegt
- [ ] C1 keine Abweichung mehr findet
- [ ] kein Netz, abgelaufene Anmeldung, abgelaufener Soloist und fehlendes Premium je eine verständliche Meldung mit nächstem Schritt zeigen
- [ ] `README.md` die Einrichtung auf Deutsch erklärt und `THIRD_PARTY.md` alle Lizenzen nennt

## Anhang A: Glas-Shader

GLSL 3.30, ein Durchgang über das ganze Fenster, gezeichnet vor allen Bauteilen. Die Paletten kommen in OKLab an, der Akzent linear. Für das direkte Umblenden mischst du die Palette vorher in OKLab, `u_change` bleibt dabei 0.

```glsl
#version 330 core
// Lichtfeld, Glasscheiben und Soundbar in einem Durchgang. Koordinaten in Punkten, Ursprung oben links.
out vec4 color;
uniform vec2  u_size;        // Fenstergröße
uniform float u_ppp;         // Pixel je Punkt
uniform float u_time;        // Sekunden
uniform vec2  u_mouse;       // Mausposition
uniform float u_mouse_on;    // 0..1, weich ein- und ausgeblendet
uniform float u_level;       // 0..1, geglättete Lautheit
uniform vec3  u_old[4];      // alte Palette in OKLab: Grundton, Licht 1, 2, 3
uniform vec3  u_new[4];      // neue Palette in OKLab
uniform float u_change;      // 0..1, Farbwechsel vom Cover aus
uniform vec2  u_origin;      // Mitte des Covers im Player
uniform vec3  u_accent;      // Akzent, linear
uniform vec4  u_panes[3];    // x, y, Breite, Höhe
uniform vec4  u_player;      // Player-Scheibe
uniform float u_pos;         // 0..1, Position im Titel
uniform float u_hist[96];    // Ausschlag, neuester Wert zuerst, 60 Werte pro Sekunde
uniform float u_glass[3];    // Durchlass je Scheibe: 0.35, große Lyrics-Scheibe 0.50
const vec3 INK = vec3(0.896, 0.905, 0.888);   // #F3F4F2 linear

vec3 oklab_to_linear(vec3 c) {
    vec3 t = vec3(c.x + 0.3963377774*c.y + 0.2158037573*c.z,
                  c.x - 0.1055613458*c.y - 0.0638541728*c.z,
                  c.x - 0.0894841775*c.y - 1.2914855480*c.z);
    t = t*t*t;
    return max(vec3( 4.0767416621*t.x - 3.3077115913*t.y + 0.2309699292*t.z,
                    -1.2684380046*t.x + 2.6097574011*t.y - 0.3413193965*t.z,
                    -0.0041960863*t.x - 0.7034186147*t.y + 1.7076147010*t.z), 0.0);
}
vec3 field(vec2 p, vec3 c[4]) {               // drei weiche Farbflecken über dem Grundton
    float a = u_size.x / u_size.y;
    vec2 u = vec2(p.x / u_size.x * a, p.y / u_size.y);
    vec2 k = (u_mouse / u_size - 0.5) * vec2(a, 1.0) * 0.03 * u_mouse_on;
    vec2 da = u - vec2(0.16*a, 0.16) - 0.06*vec2(sin(u_time*0.11), cos(u_time*0.09)) - k;
    vec2 db = u - vec2(0.86*a, 0.26) - 0.07*vec2(cos(u_time*0.08), sin(u_time*0.13)) + 0.6*k;
    vec2 dc = u - vec2(0.42*a, 1.02) - 0.06*vec2(sin(u_time*0.10 + 2.0), cos(u_time*0.07)) - 0.4*k;
    vec4 w = vec4(0.22, exp(-dot(da,da)/0.30), exp(-dot(db,db)/0.24), exp(-dot(dc,dc)/0.26));
    vec3 lab = (c[0]*w.x + c[1]*w.y + c[2]*w.z + c[3]*w.w) / (w.x + w.y + w.z + w.w);
    return oklab_to_linear(lab) * (1.0 + 0.14*u_level);
}
vec3 light(vec2 p) {                          // neue Farbe breitet sich vom Player-Cover aus
    if (u_change <= 0.0) return field(p, u_old);
    float r = u_change * 1.5, d = distance(p, u_origin) / u_size.x;
    return mix(field(p, u_old), field(p, u_new), 1.0 - smoothstep(r - 0.35, r, d));
}
float box(vec2 p, vec4 r, float k) {
    vec2 q = abs(p - r.xy - r.zw*0.5) - r.zw*0.5 + k;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - k;
}
float hist(float i) {                         // Catmull-Rom durch den Verlaufspuffer
    i = clamp(i, 0.0, 94.99); int k = int(i); float f = i - float(k);
    float a = u_hist[max(k-1, 0)], b = u_hist[k], c = u_hist[k+1], d = u_hist[min(k+2, 95)];
    return b + 0.5*f*(c - a + f*(2.0*a - 5.0*b + 4.0*c - d + f*(3.0*(b - c) + d - a)));
}
float wave(float x) {                         // Welle läuft vom Abspielkopf nach außen
    float d = abs(x - u_player.x - u_pos*u_player.z);
    return 11.0 * hist(d / 8.0) * exp(-d / 280.0);
}
vec3 glass(vec2 p, float d, vec4 r, vec3 f, float k) {
    float s = -d, e = pow(clamp(1.0 - s/10.0, 0.0, 1.0), 2.0);
    vec2  c = (p - r.xy - r.zw*0.5) / (r.zw*0.5);
    float line = 1.0 - smoothstep(0.35, 1.25, s);
    float top  = smoothstep(0.0, 1.0, -c.y) * smoothstep(1.4, 0.9, abs(c.x));
    float m    = distance(p, u_mouse);
    float rim  = exp(-m*m / (2.0*90.0*90.0)) * u_mouse_on;
    return f*mix(k, k + 0.27, e) + line*(0.022 + 0.10*top) + rim*(0.50*line + 0.05*e);
}
void main() {
    vec2 p = vec2(gl_FragCoord.x, u_size.y*u_ppp - gl_FragCoord.y) / u_ppp;
    vec3 f = light(p), v = f*0.92;
    for (int i = 0; i < 3; i++) {
        float d = box(p, u_panes[i], 10.0);
        if (d < 1.0) v = mix(glass(p, min(d, 0.0), u_panes[i], f, u_glass[i]), v, smoothstep(-0.5, 0.5, d));
    }
    // Player-Scheibe: ihre Oberkante IST die Soundbar und wölbt sich mit der Welle
    float w = wave(p.x);
    vec2  q = vec2(p.x, p.y + w*(1.0 - smoothstep(u_player.y, u_player.y + 40.0, p.y)));
    float d = box(q, u_player, 10.0);
    if (d < 1.0) v = mix(glass(q, min(d, 0.0), u_player, f, 0.35), v, smoothstep(-0.5, 0.5, d));
    float x0 = u_player.x + u_pos*u_player.z, x1 = u_player.x + u_player.z;
    float e = abs(p.y + w - u_player.y - 1.0);
    float ends = smoothstep(u_player.x + 4.0, u_player.x + 14.0, p.x) * (1.0 - smoothstep(x1 - 14.0, x1 - 4.0, p.x));
    float played = 1.0 - smoothstep(x0 - 0.6, x0 + 0.6, p.x);
    v = mix(v, mix(INK*0.16, u_accent, played), (1.0 - smoothstep(1.0, 2.1, e)) * ends);
    v += u_accent * smoothstep(0.0, 160.0, x0 - p.x) * ends * exp(-e/8.0) * (0.03 + 0.08*u_level);
    float head = box(p, vec4(x0 - 1.5, u_player.y - wave(x0) - 6.0, 3.0, 14.0), 1.5);
    v = mix(v, INK, 1.0 - smoothstep(-0.4, 0.6, head));
    v = pow(max(v, 0.0), vec3(1.0/2.2));                 // egui erwartet Gamma-kodierte Werte
    v += (fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5453) - 0.5) * 0.012;
    color = vec4(v, 1.0);
}
```

## Anhang B: Quellen

- Soloist: [Überblick](https://developer.spotify.com/documentation/soloist/concepts/overview), [Einrichtung](https://developer.spotify.com/documentation/soloist/tutorials/getting-started), [Kommandozeile](https://developer.spotify.com/documentation/soloist/reference/command-line), [WebSocket-Schnittstelle](https://developer.spotify.com/documentation/soloist/reference/websocket-api)
- Web API: [Änderungen Dezember 2026](https://developer.spotify.com/documentation/web-api/references/changes/december-2026), [Änderungen Februar 2026](https://developer.spotify.com/documentation/web-api/references/changes/february-2026), [Zugangsstufen](https://developer.spotify.com/personal/documentation/web-api/concepts/access-tiers)
- Regeln: [Developer Policy](https://developer.spotify.com/policy), [Gestaltungsregeln](https://developer.spotify.com/documentation/design)
- Lyrics: [LRCLIB](https://lrclib.net/docs)
- librespot: [Audio-Schlüssel-Problem](https://github.com/librespot-org/librespot/issues/1649)
- Referenzprojekt: [Spotifast](https://github.com/crmne/spotifast), besonders `docs/_reference/soloist.md` und `src/soloist/`
