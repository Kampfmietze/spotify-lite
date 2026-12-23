# Saite

Eine native Spotify-App für Windows 11, komplett in Rust. Privat, nur für diesen Rechner: kein öffentliches Repo, kein veröffentlichter Build.

## Einrichten (einmalig, mit Spotify Premium)

Starte **Saite** über die Taskleiste oder das Startmenü. Die App führt durch drei Schritte.

**1. Konto verbinden**
1. Klick auf „Dashboard öffnen“ und dort auf „Create app“.
2. Name und Beschreibung sind frei. Der Name darf nicht mit „Spot“ beginnen.
3. Trag als Redirect-URI genau `http://127.0.0.1:8898/callback` ein (in der App lässt sie sich kopieren).
4. Wähl „Web API“ und speichere.
5. Kopier die **Client ID** in die App und klick auf „Anmelden“. Das Client Secret wird nicht gebraucht.

**2. Soloist laden**
1. Klick auf „Soloist laden“. Die App holt Spotifys Player direkt von Spotify.
2. Klick auf „Soloist-Seite öffnen“, erzeuge einen Schlüssel und füg ihn in die App ein. Gib ihn niemandem.

**3. Gerät koppeln**
1. Öffne die Spotify-App auf diesem Rechner und spiel einen Titel.
2. Wähl dort in der Geräteliste „Saite“. Fragt die Windows-Firewall nach, erlaube private Netzwerke.
3. Klick in Saite auf „Fertig“. Die Spotify-App kannst du danach schließen.

Soloist läuft 90 Tage nach seinem Baudatum ab. Saite weist ab 14 Tagen vorher darauf hin und lädt auf Klick die neue Fassung. Die Anmeldung bei Spotify gilt 180 Tage.

## Tasten

| Taste | Wirkung |
|---|---|
| Leertaste | Play und Pause |
| Strg+← / Strg+→ | Titel zurück und vor |
| Strg+K | Suche |
| L, Q, M | Lyrics, Warteschlange, stumm |
| Esc | schließt, was offen ist |
| Maustasten 4 und 5 | zurück und vor |

Klick markiert, Doppelklick spielt, Rechtsklick öffnet das Menü. Titel lassen sich auf Playlists in der Bibliothek ziehen.

## Wo liegt was?

| Ort | Inhalt |
|---|---|
| `%APPDATA%\Saite\settings.json` | Farben, Lautstärke, Client ID |
| `%LOCALAPPDATA%\Saite\cache` | Cover, Lyrics, Bibliothek |
| `%LOCALAPPDATA%\Saite\soloist` | Soloist, sein Schlüssel und sein Zwischenspeicher |
| Windows-Anmeldeinformationen, „Saite“ | Anmeldung bei Spotify |
| `%APPDATA%\Saite\spotify-logo.png` | optional: weißes Spotify-Logo von [Spotifys Gestaltungsseite](https://developer.spotify.com/documentation/design). Ohne die Datei steht dort Text |

## Demo ohne Konto

```
saite --demo
saite --demo --farben Nordsee
saite --demo --shot lyrics bild.png
saite --demo --szenario 30          # Messlauf: RAM und CPU über 30 Minuten Musik
```

## Bauen

Braucht Rust `nightly` (steht in `rust-toolchain.toml`) und die Visual Studio Build Tools.

```
cargo build --release
powershell -ExecutionPolicy Bypass -File tools\install.ps1
```

`tools/logo.py` zeichnet das Symbol, `tools/anheften.py` heftet Saite an die Taskleiste, `tools/lizenzen.py` erneuert `THIRD_PARTY.md`.
