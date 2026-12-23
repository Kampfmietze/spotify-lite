# Status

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
