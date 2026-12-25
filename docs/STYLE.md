## 3. Stil

> **Geändert mit dem Auftrag „Spotify Lite“ (12/2026).** Wo er der ersten Fassung widerspricht, gilt der neue Auftrag. Neu sind die Ruheansicht, fünf Stufen der Durchsicht, die Tönung hinter Text, 64 % für inaktive Lyrics und Übergänge von 120 bis 200 ms. Aufgehoben sind für die Ruheansicht „Cover werden nie animiert“ und „außer Soundbar und Lichtfeld reagiert nichts auf die Musik“.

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
- Es gibt zwei Textstufen: 100 % und 72 %. Mit den Grenzen oben hält auch die schwächere auf jeder Scheibe und in jedem Zustand mindestens 4,5:1. 64 % gilt für inaktive Lyrics-Zeilen (85 % unter der Maus) und hält ebenfalls 4,5:1. 45 % ist nur für Deaktiviertes erlaubt.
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
- **Menüs, Tooltips und Farbfeld:** deckend, Grundton auf L 0,20 angehoben, Radius 8, ein weicher Schatten und eine Kante aus Weiß 10 %. Nur sie und das Cover der Ruheansicht haben Schatten.
- **Durchsicht:** fünf Stufen, jede verändert das ganze Glas gemeinsam (`style::LOOKS`).

| Stufe | Lichtfeld | Scheiben | Kantenlicht | Farbkraft |
|---|---|---|---|---|
| Aus | 0 % | 0 % | 1,0 | 1,0 |
| Leicht | 15 % | 5 % | 1,0 | 1,0 |
| **Mittel** (Voreinstellung) | 42 % | 24 % | 1,4 | 1,15 |
| Stark | 70 % | 48 % | 1,9 | 1,3 |
| Sehr stark | 96 % | 76 % | 2,6 | 1,5 |

- **Hinter Text ist das Glas dichter:** 90 % deckend und dunkler, mit einem Rand, der auf 48 Punkten ausläuft. Alles Lesbare geht durch `widgets::put` oder `widgets::glyph`, die melden ihre Fläche selbst. Wer Text anders zeichnet, verliert die Lesbarkeit. Listen bekommen dazu eine leichte durchgehende Tönung (30 %).
- **Ohne Fokus:** Windows macht aus Acryl eine graue Fläche, sobald ein Fenster inaktiv wird. `win::acrylic` meldet Windows deshalb immer einen aktiven Rahmen. Acryl staucht die Helligkeit des Desktops auf 54 bis 146 von 255 und lässt seine Farben stehen.
- Sind die Transparenzeffekte in Windows aus, gilt „Aus“.

### Ruheansicht

Ist das Fenster zu sehen, aber ein anderes Programm vorn und läuft Musik, bleiben nach 3 Sekunden (einstellbar: 3, 10, 30) nur Cover und Lyrics.

- **Nur bei Musik:** Ohne laufende Wiedergabe wird das Cover nicht groß. Bei Pause kommt nach 1 Sekunde die normale Ansicht; so lange darf die Musik zwischen zwei Titeln aussetzen.
- **Lyrics:** Gibt es Text mit Zeitstempeln, rückt das Cover nach links (600 ms), rechts läuft der Text mit. Das Cover wird nie überdeckt. Die Spalte schwebt nicht mit, und das Licht dahinter ist auf 30 % gedämpft. Ohne solchen Text bleibt das Cover in der Mitte. Während des Ladens bewegt es sich nicht.

- Es wächst in 500 ms vom Player in die Mitte, 60 % der kleineren Fensterseite, unbeschnitten. Zurück geht es in 250 ms. Der Klick, der das Fenster holt, löst nichts aus.
- Bewegt sich die Maus über dem großen Cover, kommt die normale Ansicht ohne Klick und bleibt, bis die Maus das Fenster verlässt. Dann beginnt die Wartezeit neu. Eine liegende Maus zählt nicht.
- Es schwebt um 6 Punkte, eine Runde dauert 6 Sekunden. Links und rechts liegt Licht in den Farben des Covers, das auf die Werte der Soundbar hört: Anstieg mindestens 80 ms, Abfall mindestens 400 ms. Es leuchtet, es blitzt nicht.
- Darunter Titel und Künstler. Sie gleiten wie das Cover zwischen den Pixeln (`widgets::gliding`), sonst hüpft der Text.
- 30 Bilder pro Sekunde, bei Übergängen und wenn die Lyrics nachrücken 60. Verdeckt oder minimiert wird nichts gezeichnet. Ohne Titel bleibt die normale Ansicht, ohne Windows-Animationen gibt es nur das Cover.
- Die Durchsicht ist hier um ein Drittel geringer, damit das Coverlicht gegen den Desktop besteht.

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
- In der normalen Ansicht reagiert außer Soundbar und Lichtfeld nichts auf die Musik.

### Lyrics

- **Kompakt** stehen sie in „Läuft gerade“. **Groß** öffnen sie sich über das Mikrofon-Symbol oder `L`: Inhalt und „Läuft gerade“ verschmelzen dann zu einer Scheibe.
- Die aktive Zeile hat 100 %, alle anderen 64 %, oben und unten laufen sie aus. Sie steht bei 40 % der Höhe, linksbündig.
- Animiert werden nur Deckkraft und Position, nie die Schriftgröße. Sonst springt der Umbruch, und der Schrift-Atlas wächst im RAM.
- Ein Klick auf eine Zeile springt dorthin. Scrollt man selbst, pausiert das Mitlaufen, und der Knopf „Zur aktuellen Zeile“ holt es zurück.
- Ohne Zeitstempel ist es ruhiger Text zum Scrollen. Wort für Wort gibt LRCLIB nicht her, täusch es nicht vor.
- Fehlt der Text, steht dort: „Für diesen Titel gibt es bei LRCLIB keinen Text.“ Die Quelle steht immer klein dabei.

### Cover

Cover werden nie beschnitten, weichgezeichnet, verzerrt oder überdeckt. Bewegen dürfen sie sich nur in der Ruheansicht. Das verlangen Spotifys Gestaltungsregeln, und es sieht besser aus. Radius 4, ab 100 Punkten Kantenlänge 8. Der Play-Knopf erscheint bei Hover in der Nummernspalte oder neben dem Titel, nicht auf dem Cover. „Läuft gerade“ zeigt unten das unveränderte weiße Spotify-Logo (mindestens 70 px breit; in den Referenzbildern fehlt es) und den Link „In Spotify öffnen“.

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

Andere Größen gibt es nicht. Ziffern in Zeiten müssen gleich breit stehen, sonst zittert die Anzeige. Symbole: Phosphor über `egui-phosphor`, „regular“ für aus, „fill“ für an. Im Player steht ein eingeschaltetes Symbol stattdessen dunkel auf einer Akzentfläche, bei allen Knöpfen gleich.

### Bewegung

| Auslöser | Was passiert | Dauer |
|---|---|---|
| Neuer Titel, Farben vom Cover | Die neue Farbe breitet sich vom Cover im Player über das Fenster aus | 900 ms, sanft auslaufend |
| Farbe von Hand geändert | Das ganze Fenster blendet direkt um, ebenso bei neuer Durchsicht | 200 ms |
| Maus bewegt sich | Mauslicht folgt mit 80 ms, das Lichtfeld mit 600 ms Verzögerung | laufend |
| Zeile unter der Maus | Fläche erscheint, verschwindet | 120 ms, 160 ms |
| Scheibe öffnet sich | gleitet 24 Punkte ein | 200 ms |
| Seite gewechselt | die alte blendet aus, die neue gleitet 28 Punkte herein: vorwärts von rechts, zurück von links, große Lyrics von unten | 70 ms, 200 ms |
| Anderer Inhalt in der rechten Scheibe | ebenso | 70 ms, 200 ms |
| Farbfeld | gleitet 16 Punkte herunter und blendet ein, beim Schließen zurück | 200 ms |
| Neue Lyrics-Zeile | wird hell, die Spalte rückt nach | 200 ms, Feder 350 ms |

Innerhalb einer Seite erscheinen Listen ohne eigene Einblendung. Sind in Windows die Animationseffekte aus, stehen Lichtfeld und Soundbar still, und Seiten wechseln sofort. Sind die Transparenzeffekte aus, entfällt die Durchsicht.

### Bedienung

- **Klick** markiert, **Doppelklick** spielt, Strg und Umschalt wählen mehrere Zeilen. Aus der Suche spielt nur dieser Titel, danach empfiehlt Spotify. Eine Auswahl spielt genau die gewählten.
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
