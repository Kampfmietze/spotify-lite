//! Spotify-IDs als 16 Byte statt 22 Zeichen Text. Das spart bei langen Playlists viel RAM.
use std::fmt;

/// Eine Spotify-ID: 22 Zeichen Base62 sind genau 128 Bit.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id(pub [u8; 16]);

const ALPHABET: &[u8; 62] = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";

impl Id {
    pub fn parse(s: &str) -> Option<Self> {
        if s.len() != 22 {
            return None;
        }
        let mut n: u128 = 0;
        for b in s.bytes() {
            let d = ALPHABET.iter().position(|a| *a == b)? as u128;
            n = n.checked_mul(62)?.checked_add(d)?;
        }
        Some(Self(n.to_be_bytes()))
    }
    /// Für Demo-Daten und Tests.
    pub const fn from_num(n: u128) -> Self {
        Self(n.to_be_bytes())
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut n = u128::from_be_bytes(self.0);
        let mut out = [b'0'; 22];
        for slot in out.iter_mut().rev() {
            *slot = ALPHABET[(n % 62) as usize];
            n /= 62;
        }
        f.write_str(std::str::from_utf8(&out).map_err(|_| fmt::Error)?)
    }
}
impl fmt::Debug for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    Track,
    Album,
    Artist,
    Playlist,
}

impl Kind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Track => "track",
            Self::Album => "album",
            Self::Artist => "artist",
            Self::Playlist => "playlist",
        }
    }
}

/// `spotify:<art>:<id>`
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Uri {
    pub kind: Kind,
    pub id: Id,
}

impl Uri {
    pub const fn new(kind: Kind, id: Id) -> Self {
        Self { kind, id }
    }
    /// Versteht `spotify:track:…`. Alles andere, etwa lokale Dateien, ergibt `None`.
    pub fn parse(s: &str) -> Option<Self> {
        let mut parts = s.strip_prefix("spotify:")?.split(':');
        let kind = match parts.next()? {
            "track" => Kind::Track,
            "album" => Kind::Album,
            "artist" => Kind::Artist,
            "playlist" => Kind::Playlist,
            _ => return None,
        };
        let id = Id::parse(parts.next()?)?;
        parts.next().is_none().then_some(Self { kind, id })
    }
    pub fn web_url(&self) -> String {
        format!("https://open.spotify.com/{}/{}", self.kind.as_str(), self.id)
    }
}
impl fmt::Display for Uri {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "spotify:{}:{}", self.kind.as_str(), self.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hin_und_zurueck() {
        let s = "2JRo0gjbX4GrCqBYdRohoo";
        assert_eq!(Id::parse(s).unwrap().to_string(), s);
        let u = "spotify:album:4aawyAB9vmqN3uQ7FjRGTy";
        assert_eq!(Uri::parse(u).unwrap().to_string(), u);
        assert!(Uri::parse("spotify:local:a:b:c:1").is_none());
        assert!(Id::parse("zu-kurz").is_none());
    }
}
