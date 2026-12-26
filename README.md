# Spotify Lite

A small, native Spotify player for Windows 11. Written in Rust, no browser inside.

About 130 MB of RAM in daily use, plus 40 MB for Spotify's own playback engine. No CPU load when idle.

## Requirements

- Windows 11
- Spotify Premium
- [Rust](https://rustup.rs) and the [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) (C++)

## Install

```powershell
git clone https://github.com/Kampfmietze/spotify-lite.git
cd spotify-lite
cargo build --release
powershell -ExecutionPolicy Bypass -File tools\install.ps1
```

Open **Spotify Lite** from the Start menu. It walks you through the setup once:

1. **Connect:** create a "Web API" app in the [Spotify dashboard](https://developer.spotify.com/dashboard). Its name must not start with "Spot". Use the redirect URI `http://127.0.0.1:8898/callback`, then paste the Client ID.
2. **Load the player:** the app downloads it from Spotify and asks for a key.
3. **Pair:** play a song in the official Spotify app and pick "Spotify Lite" as the device.

No `.env` file and no client secret. Your login stays in the Windows Credential Manager.

---

The interface is in German. [Full guide](docs/ANLEITUNG.md) · [Third-party licenses](THIRD_PARTY.md)
