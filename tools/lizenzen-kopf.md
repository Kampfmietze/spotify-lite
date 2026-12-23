# Fremder Code und Lizenzen

Saite ist ein privates Projekt und wird nicht weitergegeben. `soloist.exe` gehört Spotify, liegt nicht bei und wird bei der Einrichtung direkt von Spotify geladen.

## Spotifast (MIT)

<https://github.com/crmne/spotifast>. Eng angelehnt oder übernommen:

- `crates/engine`: das Windows-Job-Objekt, das Soloist mit der App beendet (Vorlage `owned.rs`), und die Deutung von `soloist --version`
- `crates/levels`: der gemessene Lautstärkeverlauf unter 10 % (Vorlage `soloist/native.rs`)

Das Aussehen wurde nicht übernommen.

```
MIT License

Copyright (c) 2026 Carmine Paolino

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Schriften und Daten

- **Phosphor Icons** (MIT) über `egui-phosphor`
- **Segoe UI Variable** und Ersatzschriften kommen aus dem installierten Windows und liegen nicht bei
- **LRCLIB** liefert die Lyrics zur Laufzeit, <https://lrclib.net>
- Cover und Metadaten kommen zur Laufzeit von Spotify
- Logo, Demo-Cover und Demo-Texte sind für Saite entstanden (`tools/logo.py`, `app/src/demo.rs`)
