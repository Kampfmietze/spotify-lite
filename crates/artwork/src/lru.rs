//! Zwischenspeicher mit Grenze in Bytes. `app` legt darin Texturen ab.
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

struct Slot<T> {
    px: u16,
    stamp: u64,
    bytes: usize,
    value: T,
}

/// Schlüssel ist (URL, Kantenlänge). Was am längsten nicht gelesen wurde, fällt zuerst heraus.
pub struct Lru<T> {
    /// Erst nach URL, damit `get` ohne neuen `Arc` auskommt: Es läuft je Bild für jedes sichtbare Cover.
    slots: HashMap<Arc<str>, Vec<Slot<T>>>,
    /// Zeitstempel => Schlüssel, ältester zuerst.
    order: BTreeMap<u64, (Arc<str>, u16)>,
    clock: u64,
    bytes: usize,
    limit: usize,
}

impl<T> Lru<T> {
    pub fn new(limit_bytes: usize) -> Self {
        Self { slots: HashMap::new(), order: BTreeMap::new(), clock: 0, bytes: 0, limit: limit_bytes }
    }
    pub fn len(&self) -> usize {
        self.order.len()
    }
    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }
    pub fn bytes(&self) -> usize {
        self.bytes
    }
    /// Frischt den Eintrag auf.
    pub fn get(&mut self, url: &str, px: u16) -> Option<&T> {
        let slot = self.slots.get_mut(url)?.iter_mut().find(|s| s.px == px)?;
        let key = self.order.remove(&slot.stamp)?;
        self.clock += 1;
        slot.stamp = self.clock;
        self.order.insert(self.clock, key);
        Some(&slot.value)
    }
    /// Gibt verdrängte Werte zurück, auch einen ersetzten. Passt der neue Wert allein nicht in die Grenze,
    /// kommt er selbst zurück.
    pub fn insert(&mut self, url: Arc<str>, px: u16, bytes: usize, value: T) -> Vec<T> {
        let mut out: Vec<T> = self.remove(&url, px).into_iter().collect();
        if bytes > self.limit {
            out.push(value);
            return out;
        }
        while self.bytes + bytes > self.limit {
            let Some((_, (url, px))) = self.order.first_key_value() else { break };
            let (url, px) = (url.clone(), *px);
            out.extend(self.remove(&url, px));
        }
        self.clock += 1;
        self.bytes += bytes;
        self.order.insert(self.clock, (url.clone(), px));
        self.slots.entry(url).or_default().push(Slot { px, stamp: self.clock, bytes, value });
        out
    }
    fn remove(&mut self, url: &str, px: u16) -> Option<T> {
        let list = self.slots.get_mut(url)?;
        let slot = list.swap_remove(list.iter().position(|s| s.px == px)?);
        if list.is_empty() {
            self.slots.remove(url);
        }
        self.order.remove(&slot.stamp);
        self.bytes -= slot.bytes;
        Some(slot.value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuenfhundert_cover_bleiben_im_budget() {
        let limit = 24 << 20;
        let mut lru = Lru::new(limit);
        let mut gone = 0;
        for i in 0..500usize {
            let px = if i % 3 == 0 { 320u16 } else { 56 };
            let bytes = usize::from(px) * usize::from(px) * 4;
            gone += lru.insert(format!("https://x/{i}").into(), px, bytes, vec![0u8; 1]).len();
            assert!(lru.bytes() <= limit);
            assert_eq!(lru.len() + gone, i + 1);
        }
        assert!(gone > 0 && lru.get("https://x/499", 56).is_some() && lru.get("https://x/0", 320).is_none());
    }
    #[test]
    fn get_frischt_auf() {
        let mut lru = Lru::new(30);
        for (i, u) in ["a", "b", "c"].into_iter().enumerate() {
            assert!(lru.insert(u.into(), 1, 10, i).is_empty());
        }
        assert_eq!(lru.get("a", 1), Some(&0));
        assert_eq!(lru.get("a", 2), None);
        assert_eq!(lru.insert("d".into(), 1, 10, 3), [1]);
        assert_eq!(lru.insert("e".into(), 1, 20, 4), [2, 0]);
        assert_eq!((lru.len(), lru.bytes()), (2, 30));
    }
    #[test]
    fn ersetzen_und_zu_gross() {
        let mut lru = Lru::new(30);
        lru.insert("a".into(), 1, 10, 'x');
        assert_eq!(lru.insert("a".into(), 1, 20, 'y'), ['x']);
        assert_eq!(lru.bytes(), 20);
        assert_eq!(lru.insert("b".into(), 1, 31, 'z'), ['z']);
        assert_eq!((lru.len(), lru.is_empty()), (1, false));
    }
}
