# Stand der Web API

Geprüft am 23.12.2026 gegen die OpenAPI-Beschreibung der Stufe „Personal“
(`https://developer.spotify.com/reference/web-api/open-api-schema-personal.yaml`), die Änderungslisten Februar bis Dezember 2026
und die Konzeptseiten (Scopes, Quotas & Rate Limits, Refresh Tokens, Playlists, API Calls).
Die Endpunktseiten selbst gibt es nicht als `.md` (404), die Beschreibung oben enthält dasselbe.
„Echt geprüft“ heißt: mit einem echten Konto aufgerufen. Das ist bisher nirgends geschehen, die Tests laufen gegen einen lokalen Server.

| Endpunkt | Wofür | Laut Doku geprüft | Echt geprüft | Besonderheiten |
|---|---|---|---|---|
| `GET accounts/authorize` | `SignIn` | ja | nein | PKCE S256, `state`. Redirect `http://127.0.0.1:8898/callback` muss im Dashboard stehen |
| `POST accounts/api/token` | Code tauschen, erneuern | ja | nein | Refresh-Token gilt 180 Tage ab Anmeldung, Erneuern verlängert nicht. Ein mitgeliefertes neues ersetzt das alte. `invalid_grant` = abgemeldet, `invalid_client` = Client ID falsch, Token bleibt |
| `GET /me` | `SignedIn`, eigene Playlists erkennen | ja | nein | `product` wird nicht mehr geliefert, `Me.premium` ist also `None` |
| `GET /me/playlists` | `Library` | ja | nein | 50 je Seite, Einträge können `null` sein |
| `GET /me/albums` | `Library` | ja | nein | 50 je Seite |
| `GET /me/following?type=artist` | `Library` | ja | nein | 50 je Seite, blättert mit `after` statt `offset` |
| `GET /me/player/recently-played` | `Home` | ja | nein | höchstens 50, doppelte Titel entfernt |
| `GET /me/top/artists`, `/me/top/tracks` | `Home` | ja | nein | je 20, Zeitraum Voreinstellung (etwa 6 Monate) |
| `GET /playlists/{id}` | Kopf von `Tracks` | ja | nein | mit `fields`; `snapshot_id` entscheidet über den Zwischenspeicher |
| `GET /playlists/{id}/items` | `Tracks` | ja | nein | 100 je Seite, mit `fields`. Die Zeile heißt `item`, `track` ist veraltet. Die Beispiele zu `fields` in der Doku nennen noch `track`. Von Spotify erstellte Playlists: 404 |
| `GET /me/tracks` | `Tracks` der Lieblingssongs | ja | nein | 50 je Seite, hier heißt das Feld weiter `track` |
| `GET /albums/{id}` | `Tracks` eines Albums | ja | nein | enthält die erste Titelseite; Größe nicht dokumentiert, fehlende Titel werden nachgeladen |
| `GET /albums/{id}/tracks` | `Tracks` ab Seite 2 | ja | nein | 50 je Seite, Titel ohne `album` |
| `GET /artists/{id}` | `Artist` | ja | nein | |
| `GET /artists/{id}/albums` | `Artist` | ja | nein | nur noch 10 je Seite. Alben und Singles, höchstens 100 |
| `GET /search` | `Search` | ja | nein | 10 je Art, `offset + limit` bis 1000, Suchtext bis 250 Zeichen |
| `GET /me/library/contains` | `CheckSaved` | ja | nein | 40 URIs je Anfrage |
| `PUT /me/library`, `DELETE /me/library` | `SetSaved`, `Unfollow` | ja | nein | 40 URIs je Anfrage, in der Adresse statt im Rumpf |
| `POST /me/playlists` | `CreatePlaylist` | ja | nein | wird privat angelegt, Voreinstellung von Spotify wäre öffentlich |
| `PUT /playlists/{id}` | `RenamePlaylist` | ja | nein | |
| `POST /playlists/{id}/items` | `AddToPlaylist` | ja | nein | 100 je Anfrage |
| `DELETE /playlists/{id}/items` | `RemoveFromPlaylist` | ja | nein | 100 je Anfrage, Rumpf `{"items":[{"uri":…}]}`. Entfernt jedes Vorkommen des Titels. Lokale Dateien gehen so nicht |
| `GET /me/player/devices` | `Devices`, Namen auflösen | ja | nein | nicht steuerbare Geräte (`is_restricted`) lassen wir weg |
| `PUT /me/player` | `Transfer` | ja | nein | `play: false` heißt laut Doku „Zustand behalten“, nicht „anhalten“ |
| `PUT /me/player/play` | `PlayContext`, `PlayTracks` | teils | nein | `offset` nur bei Album und Playlist dokumentiert. `spotify:user:<id>:collection` für die Lieblingssongs steht nicht in der Doku. `uris`: keine Grenze dokumentiert, wir senden höchstens 500 |

**Lieblingssongs auf Soloist:** Spotifast (`src/app.rs`, `liked_songs_as_list`) hält fest, dass Soloist den Kontext
`spotify:user:<id>:collection` nicht laden kann (Spotify antwortet Soloist mit 404), und schickt stattdessen die geladenen Titel als Liste.
Das ist bei uns noch nicht nachgestellt. Bestätigt es sich, nimmt die App `PlayTracks` mit den Titeln ab der gewählten Zeile.

## Empfehlungen

Die Web API liefert uns keine. Soloist schon, geprüft am 25.12.2026 mit echtem Konto (Soloist 2.1.1.8):

| Start | Danach in der Warteschlange |
|---|---|
| Soloist, `play` mit der URI eines Titels | 50 passende Titel mit `source: autoplay` |
| Web API, Liste aus Titeln (`uris`), beim letzten Titel | nichts |

Deshalb startet `Action::PlaySong` über Soloist. Die Empfehlungen hängen am Autoplay des Kontos: Ist es dort aus, endet die Musik
vermutlich nach dem Titel (nicht geprüft). Einen eigenen Ersatz dafür gibt es nicht.

## Scopes

`user-library-read`, `user-library-modify`, `playlist-read-private`, `playlist-read-collaborative`, `playlist-modify-private`,
`playlist-modify-public` (auch nötig, um eine Playlist aus der Bibliothek zu nehmen), `user-follow-read`, `user-follow-modify`,
`user-top-read`, `user-read-recently-played`, `user-read-playback-state`, `user-modify-playback-state`.

Nicht angefragt: `user-read-private` liefert Apps der Stufe „Personal“ laut Doku keine Daten, `user-read-currently-playing` braucht kein Befehl.

## Weiterladen von Titeln

- Eine Seite umfasst `lite_api::page_size(of)` Zeilen: 100 bei Playlists, sonst 50.
- Lokale Dateien, Podcastfolgen und verschwundene Titel fehlen in `tracks`, zählen aber in `total` mit. Die nächste Seite beginnt bei
  `offset + page_size(of)`, nicht bei der Zahl geladener Titel: `lite_api::next_offset(of, offset, page.total)`, `None` heißt fertig.
- `offset` ist der Wert aus `ApiEvent::Tracks`. Ein krummer Wert in `ApiCmd::Tracks` wird auf den nächsten Seitenanfang aufgerundet,
  das Ereignis nennt den gerundeten.

## Fehler und Drosselung

- 429 ohne `reason`: Alle Anfragen warten. Bis 5 s still, darüber endet jeder Befehl sofort mit `Fault::Throttled(s)`.
- 429 mit `QUOTA_EXCEEDED`: Die Doku verbietet automatische Wiederholung, und die Wartezeit kann lang sein. Deshalb sperrt das nur die
  betroffene Gruppe (Konto, Bibliothek, Playlist, Katalog, Suche, Wiedergabe). Die Gruppen sind unsere Annahme, Spotify nennt die echten nicht.
- Sammelabrufe wie `GET /tracks?ids=` zählen je Eintrag eine Einheit. Sie sparen also kein Kontingent und werden nicht benutzt.
- 5xx: Lesen zweimal, `PUT` und `DELETE` einmal, `POST` nie wiederholen, denn das könnte doppelt anlegen.

## Auf der Platte

Unter `<cache_dir>/api`: `me`, `library`, `home`, `playlist/<id>/…` (je `snapshot_id`), `album/<id>/…` und `artist/<id>` (24 h),
`liked/…` (nur als Ersatz ohne Verbindung). Dateien älter als 30 Tage räumt der Start weg, Abmelden löscht alles.
Das Refresh-Token liegt nur in der Windows-Anmeldeinformationsverwaltung: Dienst „Spotify Lite“, Benutzer = Client ID.

## Jams

Stand 23.12.2026: **Über offizielle Schnittstellen lässt sich ein Jam weder starten noch beitreten oder verwalten.** In der App gibt es deshalb bisher keinen Jam-Knopf.

| Geprüft | Ergebnis |
|---|---|
| WebSocket-Referenz (`https://developer.spotify.com/documentation/soloist/reference/websocket-api`) | kein Befehl und kein Ereignis für Jams |
| `soloist --help`, `soloist ctl --help`, Änderungsliste | nichts zu Jams |
| echte `playback_state`-Ereignisse der installierten Version, ohne laufenden Jam | kein Jam-Feld |
| README von Soloist und Ankündigung (`https://developer.spotify.com/blog/2026-08-13-introducing-spotify-soloist`) | nennen Jam als Funktion, aber nicht, wie man ihn startet |

In der Programmdatei stehen interne Namen wie `jam_session_id`. Dokumentiert sind sie nicht, deshalb nutzt die App sie nicht.

**Zurückgestellt am 25.12.2026. Ungeklärt:** ob ein Jam aus der offiziellen Spotify-App läuft, während Spotify Lite das Wiedergabegerät ist. Mitschnitt dafür: `soloist.exe ctl trace -D "%LOCALAPPDATA%\Spotify Lite\soloist\data"`. Klappt es, kommt ein Knopf mit Anleitung. Sonst bleibt es bei dieser Begründung.
