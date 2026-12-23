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

## Rust-Pakete

**MIT OR Apache-2.0:** accesskit 0.25.2, accesskit_consumer 0.39.3, accesskit_windows 0.35.3, ahash 0.8.17, arboard 3.7.0, arrayvec 0.7.9, async-compression 0.4.54, base64 0.23.1, bitflags 2.13.2, block-buffer 0.12.3, cfg-if 1.0.5, chacha20 0.10.2, compression-codecs 0.4.49, compression-core 0.4.34, cpufeatures 0.3.2, crc32fast 1.5.6, crypto-common 0.2.2, digest 0.11.3, displaydoc 0.2.7, document-features 0.2.12, ecolor 0.38.1, eframe 0.38.1, egui 0.38.1, egui-phosphor 0.15.0, egui-winit 0.38.1, egui_glow 0.38.1, either 1.19.0, emath 0.38.1, epaint 0.38.1, euclid 0.22.14, fdeflate 0.3.7, flate2 1.1.11, font-types 0.12.7, form_urlencoded 1.2.3, futures-channel 0.3.34, futures-core 0.3.34, futures-macro 0.3.34, futures-sink 0.3.34, futures-task 0.3.34, futures-util 0.3.34, getrandom 0.4.4, guillotiere 0.7.0, half 2.7.1, hashbrown 0.17.2, http 1.6.0, httparse 1.10.1, hybrid-array 0.4.16, hyper-tls 0.6.0, idna 1.1.0, image 0.25.10, image-webp 0.2.5, ipnet 2.12.3, itertools 0.15.0, itoa 1.0.19, keyring 4.2.0, keyring-core 1.1.0, libc 0.2.192, litrs 1.1.0, lock_api 0.4.14, log 0.4.35, memmap2 0.9.12, native-tls 0.2.18, num-integer 0.1.47, num-traits 0.2.19, once_cell 1.21.4, parking_lot 0.12.5, parking_lot_core 0.9.12, percent-encoding 2.3.2, png 0.18.1, polycool 0.4.0, proc-macro2 1.0.107, profiling 1.0.18, quick-error 2.0.1, quote 1.0.47, rand 0.10.5, rand_core 0.10.1, read-fonts 0.46.0, regex 1.13.2, regex-automata 0.4.19, regex-syntax 0.8.12, reqwest 0.13.5, rustls-pki-types 1.16.0, scopeguard 1.2.0, serde 1.0.230, serde_core 1.0.230, serde_derive 1.0.230, serde_json 1.0.157, serde_spanned 1.1.3, sha1 0.11.0, skrifa 0.49.0, smallvec 1.16.7, smol_str 0.2.2, socket2 0.6.7, stable_deref_trait 1.2.1, static_assertions 1.1.0, syn 2.0.119, syn 3.0.10, thiserror 2.0.24, thiserror-impl 2.0.24, toml 1.2.3+spec-1.1.0, toml_datetime 1.1.3+spec-1.1.0, toml_parser 1.1.7+spec-1.1.0, toml_writer 1.2.0+spec-1.1.0, tungstenite 0.30.0, typenum 1.20.1, unicode-segmentation 1.14.0, url 2.5.9, version_check 0.9.5, web-time 1.1.0, webbrowser 1.2.8, weezl 0.1.12, windows 0.62.2, windows-collections 0.3.2, windows-core 0.62.2, windows-future 0.3.2, windows-implement 0.60.2, windows-interface 0.59.3, windows-link 0.101.0, windows-link 0.2.1, windows-native-keyring-store 1.1.0, windows-numerics 0.3.1, windows-result 0.4.1, windows-strings 0.5.1, windows-sys 0.52.0, windows-sys 0.61.2, windows-targets 0.52.6, windows-threading 0.2.1, windows-version 0.1.7, windows_x86_64_msvc 0.52.6

**MIT:** bytes 1.12.2, cfg_aliases 0.2.2, data-encoding 2.11.1, fax 0.2.7, glutin-winit 0.5.0, harfrust 0.15.0, http-body 1.1.0, http-body-util 0.1.5, hyper 1.13.1, hyper-util 0.1.22, mio 1.2.6, schannel 0.1.31, simd-adler32 0.3.10, slab 0.4.12, souvlaki 0.9.3, synstructure 0.14.0, tiff 0.11.3, tokio 1.55.0, tokio-macros 2.7.2, tokio-native-tls 0.3.1, tokio-tungstenite 0.30.0, tokio-util 0.7.20, tower 0.5.3, tower-http 0.6.11, tower-layer 0.3.3, tower-service 0.3.3, tracing 0.1.45, tracing-attributes 0.1.32, tracing-core 0.1.37, try-lock 0.2.5, want 0.3.2, wasapi 0.28.0, winnow 1.0.5, winresource 0.1.34, xml-rs 0.8.29, zmij 1.0.23

**Apache-2.0 OR MIT:** atomic-waker 1.1.2, autocfg 1.5.2, cmov 0.5.4, color 0.3.3, const-oid 0.10.3, ctutils 0.4.9, equivalent 1.0.3, fearless_simd 1.4.0, fearless_simd_macros 0.1.0, glifo 0.5.0, idna_adapter 1.2.2, indexmap 2.15.0, kurbo 0.13.2, linebender_resource_handle 0.1.1, nohash-hasher 0.2.0, peniko 0.6.1, pin-project-lite 0.2.19, utf8_iter 1.1.0, utf_types 1.0.0, uuid 1.30.0, vello_common 0.4.0, vello_cpu 0.4.0, window-vibrancy 0.9.0, zeroize 1.9.2

**Unicode-3.0:** icu_collections 2.4.0, icu_locale_core 2.4.0, icu_normalizer 2.4.0, icu_normalizer_data 2.4.0, icu_properties 2.4.0, icu_properties_data 2.4.0, icu_provider 2.4.0, litemap 0.8.3, potential_utf 0.1.6, tinystr 0.8.5, writeable 0.6.4, yoke 0.8.4, yoke-derive 0.8.4, zerofrom 0.1.8, zerofrom-derive 0.1.8, zerotrie 0.2.5, zerovec 0.11.9, zerovec-derive 0.11.7

**Apache-2.0:** accesskit_winit 0.34.3, gl_generator 0.14.0, glutin 0.32.3, glutin_egl_sys 0.7.1, glutin_wgl_sys 0.6.1, khronos_api 3.1.0, sync_wrapper 1.0.3, unicode-general-category 1.1.0, winit 0.30.13

**MIT OR Apache-2.0 OR Zlib:** cursor-icon 1.2.0, glow 0.17.0, raw-window-handle 0.6.2, zune-core 0.5.6, zune-jpeg 0.5.19

**Unlicense OR MIT:** aho-corasick 1.1.5, byteorder 1.5.1, byteorder-lite 0.1.0, memchr 2.8.4

**Zlib OR Apache-2.0 OR MIT:** bytemuck 1.25.2, bytemuck_derive 1.12.1

**BSL-1.0:** clipboard-win 5.5.0, error-code 3.4.0

**Zlib:** foldhash 0.2.0, zlib-rs 0.6.10

**MIT OR Zlib OR Apache-2.0:** miniz_oxide 0.8.9, miniz_oxide 0.9.1

**BSD-3-Clause OR Apache-2.0:** moxcms 0.8.2, pxfm 0.2.3

**(MIT OR Apache-2.0) AND Unicode-3.0:** unicode-ident 1.0.27, unicode-properties 0.1.5

**BSD-2-Clause OR Apache-2.0 OR MIT:** zerocopy 0.8.66, zerocopy-derive 0.8.66

**0BSD OR MIT OR Apache-2.0:** adler2 2.0.1

**Apache-2.0 AND MIT:** dpi 0.1.2

**ISC:** libloading 0.8.9

**Apache-2.0 OR GPL-2.0-only:** self_cell 1.3.0
