# Status

## Spotify Lite (Stand 25.12.2026)

| Punkt | Stand |
|---|---|
| 1 Umbenennung | fertig. Anmeldung, Einstellungen und Zwischenspeicher sind echt umgezogen, die Verknüpfung in der Taskleiste ist ausgetauscht |
| 2 Icon | in exe, Fenster, Startmenü, Mixer und Taskleiste geprüft (`shots/taskleiste.png`). Offen: Alt+Tab ansehen |
| 3 Ruheansicht | gebaut und ohne Fokus gemessen. Offen: Rückkehr mit echtem Fokus und Klick ansehen; RAM, siehe unten |
| 4 Durchsicht und Feinschliff | fertig, vor echten Fenstern in Weiß, Schwarz und Bunt aufgenommen (`shots/stufen`). Befunde: `FEINSCHLIFF.md` |
| 5 Jams | am 25.12.2026 zurückgestellt. Befund: `API_STATUS.md` |
| 6 SoundCloud | am 25.12.2026 zurückgestellt, nicht begonnen |

140 Tests bestehen, 3 sind übersprungen.

Neu am 25.12.2026: Seiten, rechte Scheibe und Farbfeld wechseln mit Übergang. Die Ruheansicht kommt nur bei laufender Musik und zeigt Lyrics neben dem Cover. Titel und Künstler darunter ruckeln nicht mehr: egui setzte den Text auf ganze Pixel, während das Cover dazwischen glitt. Aufnahmen und Messläufe öffnen sich auf einem Nebenbildschirm, ohne Fokus.

Ein Titel aus der Suche oder aus „Zuletzt gesucht“ spielt jetzt allein, danach folgen Spotifys eigene Empfehlungen dazu statt der übrigen Treffer. In der Warteschlange stehen sie unter „Empfohlen“. Befund: `API_STATUS.md`, Abschnitt „Empfehlungen“.

Neu am 24.12.2026: Ein Klick ins Suchfeld zeigt „Zuletzt gesucht“ (bis zu 20 Titel, die aus Suchtreffern gespielt oder eingereiht wurden; Abmelden löscht sie). Die Maus über dem Cover beendet die Ruheansicht ohne Klick.

### Messwerte
Privater Arbeitssatz und CPU über alle Kerne, 1280 × 800, sichtbar, ohne Fokus, `tools/messen.ps1`. Nur die App, ohne Soloist (17 bis 27 MB).

| | Leerlauf | Musik |
|---|---|---|
| vorher (erste Messung) | 78,6 MB, 0,00 % | 80,9 MB, 0,67 % |
| nach Punkt 4, normale Ansicht | 78,7 MB, 0,00 % | 83,7 MB, 0,61 % |
| nach Punkt 3, Ruheansicht | 78,2 MB, 0,00 % | 82,1 MB, 0,39 % |
| nach Punkt 4, Ruheansicht | 92,6 MB, 0,00 % | 97,3 MB, 0,46 % |

**Offen:** Der letzte Wert liegt 16,4 MB über der ersten Messung, erlaubt sind 15. Es war der erste Start dieses Builds. Vermutung, nicht geprüft: Der Grafiktreiber hat dabei die Shader übersetzt. Eine Wiederholung steht aus.

**Im Alltag (25.12.2026, laufende installierte Version vom 24.12.):** App 129 MB, Soloist 40 MB. Zusammen passt das zu den rund 166 MB, die Oliver gleichbleibend sieht. Mit echten Covern und längerer Laufzeit liegt die App also deutlich über den Messläufen oben. Die Ursache ist nicht untersucht.

### Kontrast
Schwächster gemessener Text in den Aufnahmen vor echten Fenstern: 5,5:1. Rechnerisch über alle Farbtöne, Stufen und Zustände: 4,59:1 (`text_bleibt_bei_jeder_durchsicht_lesbar`).

## Entscheidungen
- **Haltepunkte:** Das Ziel vom 23.12.2026 lautet „Werde fertig“ ohne Rückfragen. Nach Phase 0 und 2 wird deshalb nicht gewartet.
- **Renderer `glow`:** 70 MB Basis gegen 111 MB bei `wgpu` (leeres Fenster, privater Arbeitssatz).
- **Acryl bleibt an:** beim Verschieben p99 8,6 ms je Bild, kein Ruckeln.
- **Rust `nightly` 1.98:** egui 0.38 braucht 1.95, `stable` auf diesem Rechner ist 1.89 und wurde nicht angefasst.
- **Referenzbilder fehlen** auf dem Rechner. Grundlage ist allein STYLE.md.

## Messwerte S1 (Release, 1280 × 800, RX 6700 XT, 240 Hz)
| Fenster | Privat | ms je Bild p50 / p99 |
|---|---|---|
| glow, leer | 70,0 MB | 4,20 / 6,55 |
| glow mit Glas | 85,9 MB | 4,17 / 5,62 |
| glow, Glas, Acryl, bewegt | 85,8 MB | 4,29 / 8,55 |
| wgpu, leer | 111,3 MB | nicht gemessen |

## Offen, braucht Olivers Konto
- S2, S3 mit echtem Soloist, S4 mit echter Web API
