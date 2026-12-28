# Spotify Lite

Eine native Spotify-App für Windows 11, komplett in Rust. Privat, nur für diesen Rechner: kein öffentliches Repo, kein veröffentlichter Build.

## Einrichten (einmalig, mit Spotify Premium)

Starte **Spotify Lite** über die Taskleiste oder das Startmenü. Die App führt durch drei Schritte.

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
2. Wähl dort in der Geräteliste „Spotify Lite“. Fragt die Windows-Firewall nach, erlaube private Netzwerke.
3. Klick in Spotify Lite auf „Fertig“. Die Spotify-App kannst du danach schließen.

Soloist läuft 90 Tage nach seinem Baudatum ab. Spotify Lite weist ab 14 Tagen vorher darauf hin und lädt auf Klick die neue Fassung. Die Anmeldung bei Spotify gilt 180 Tage.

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

Rechtsklick auf einen Eintrag der Bibliothek heftet ihn oben an. Mit der Maus gezogen lässt er sich verschieben, und der Knopf neben dem Plus sortiert nach Name, Ersteller oder eigener Reihenfolge. Das gilt nur in Spotify Lite, Spotify selbst gibt dafür keine Schnittstelle her.

Liegt die Maus über dem Symbol in der Taskleiste, zeigt die Vorschau Knöpfe für zurück, Play/Pause und weiter.

## Wo liegt was?

| Ort | Inhalt |
|---|---|
| `%APPDATA%\Spotify Lite\settings.json` | Sprache, Farben, Lautstärke, Reihenfolge der Bibliothek, Client ID |
| `%LOCALAPPDATA%\Spotify Lite\cache` | Cover, Lyrics, Bibliothek |
| `%LOCALAPPDATA%\Spotify Lite\soloist` | Soloist, sein Schlüssel und sein Zwischenspeicher |
| Windows-Anmeldeinformationen, „Spotify Lite“ | Anmeldung bei Spotify |
| `%APPDATA%\Spotify Lite\spotify-logo.png` | optional: weißes Spotify-Logo von [Spotifys Gestaltungsseite](https://developer.spotify.com/documentation/design). Ohne die Datei steht dort Text |

## Demo ohne Konto

```
spotify-lite --demo
spotify-lite --demo --farben Nordsee
spotify-lite --demo --shot lyrics bild.png
spotify-lite --demo --szenario 30          # Messlauf: RAM und CPU über 30 Minuten Musik
```

## Bauen

Braucht Rust `nightly` (steht in `rust-toolchain.toml`) und die Visual Studio Build Tools.

```
cargo build --release
powershell -ExecutionPolicy Bypass -File tools\install.ps1
```

Spotify Lite darf dabei offen sein: Die neue Fassung liegt dann bereit und gilt ab dem nächsten Start.

`tools/anheften.py` heftet Spotify Lite an die Taskleiste, `tools/lizenzen.py` erneuert `THIRD_PARTY.md`.

`tools/setup.ps1` baut das Setup nach `target\setup`. Für ein neues Release: Version in `Cargo.toml` erhöhen, committen, dann `git tag v0.2.0` und `git push origin v0.2.0`. GitHub baut den Rest. Liegt dort eine neuere Fassung, lädt auch ein älteres Setup diese, und die App tauscht sich beim Start selbst aus (`app/src/update.rs`). Das klappt nur, solange das Repo öffentlich ist; sonst nimmt das Setup die mitgelieferte Fassung, und die App bleibt, wie sie ist.

Texte stehen je Sprache in `crates/core/src/text`. Für eine neue Sprache: Datei anlegen und eine Zeile bei `langs!` ergänzen.
