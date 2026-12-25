//! Schnelle Hash-Tabellen für viele kleine Schlüssel (Kennzeichen, Ids, Punkte).
//!
//! Die Tabellen aus `std` schützen gegen absichtlich gebaute Schlüssel aus dem
//! Netz. Das kostet Zeit, und ElektroCAD arbeitet nur mit eigenen Dateien.
//! Hier reicht ein einfacher Hash: je 8 Byte einmal mischen und malnehmen.

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

/// Wie `HashMap`, nur schneller. Anlegen mit `SchnellMap::default()`.
pub type SchnellMap<K, V> = HashMap<K, V, BuildHasherDefault<SchnellHash>>;
/// Wie `HashSet`, nur schneller. Anlegen mit `SchnellSet::default()`.
pub type SchnellSet<K> = HashSet<K, BuildHasherDefault<SchnellHash>>;

/// Große ungerade Zahl (goldener Schnitt · 2^64): verteilt die Bits gut.
const FAKTOR: u64 = 0x9E37_79B9_7F4A_7C15;

/// Der Hash selbst.
#[derive(Debug, Clone, Copy, Default)]
pub struct SchnellHash(u64);

impl SchnellHash {
    fn mischen(&mut self, wert: u64) {
        self.0 = (self.0.rotate_left(5) ^ wert).wrapping_mul(FAKTOR);
    }
}

impl Hasher for SchnellHash {
    fn write(&mut self, bytes: &[u8]) {
        let mut teile = bytes.chunks_exact(8);
        for t in &mut teile {
            self.mischen(u64::from_le_bytes(t.try_into().expect("8 Byte")));
        }
        // Rest mit Länge, damit "a" und "a\0" verschieden sind
        let rest = teile.remainder();
        if !rest.is_empty() {
            let mut wert = 0;
            for b in rest {
                wert = (wert << 8) | u64::from(*b);
            }
            self.mischen(wert | (rest.len() as u64) << 56);
        }
    }

    fn write_u8(&mut self, n: u8) {
        self.mischen(u64::from(n));
    }

    fn write_u32(&mut self, n: u32) {
        self.mischen(u64::from(n));
    }

    fn write_u64(&mut self, n: u64) {
        self.mischen(n);
    }

    fn write_i64(&mut self, n: i64) {
        self.mischen(n as u64);
    }

    fn write_usize(&mut self, n: usize) {
        self.mischen(n as u64);
    }

    fn finish(&self) -> u64 {
        // Die guten Bits stehen oben. Die Tabelle nimmt auch die unteren.
        self.0 ^ (self.0 >> 32)
    }
}

/// Liste in Stücken auf mehreren Prozessorkernen bearbeiten. Das Ergebnis hat
/// dieselbe Reihenfolge wie `liste`. `lohnt` = false: alles auf einem Kern
/// (kleine Pläne sind so schneller fertig, als Helfer starten können).
pub fn parallel<T: Sync, E: Send>(liste: &[T], lohnt: bool, f: impl Fn(&T) -> E + Sync) -> Vec<E> {
    let kerne = std::thread::available_parallelism().map_or(1, |n| n.get());
    let helfer = kerne.min(8).min(liste.len());
    if !lohnt || helfer < 2 {
        return liste.iter().map(f).collect();
    }
    let stueck = liste.len().div_ceil(helfer);
    let f = &f;
    std::thread::scope(|s| {
        let laufend: Vec<_> = liste
            .chunks(stueck)
            .map(|teil| s.spawn(move || teil.iter().map(f).collect::<Vec<E>>()))
            .collect();
        laufend
            .into_iter()
            .flat_map(|h| h.join().expect("Helfer darf nicht abstürzen"))
            .collect()
    })
}

/// Zwei Rechnungen gleichzeitig, wenn es sich lohnt, sonst nacheinander.
pub fn beide<A: Send, B: Send>(
    lohnt: bool,
    a: impl FnOnce() -> A + Send,
    b: impl FnOnce() -> B,
) -> (A, B) {
    if !lohnt || std::thread::available_parallelism().map_or(1, |n| n.get()) < 2 {
        return (a(), b());
    }
    std::thread::scope(|s| {
        let a = s.spawn(a);
        let b = b();
        (a.join().expect("Helfer darf nicht abstürzen"), b)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Punkt;
    use std::hash::{BuildHasher, Hash};

    fn hash(t: impl Hash) -> u64 {
        BuildHasherDefault::<SchnellHash>::default().hash_one(t)
    }

    #[test]
    fn aehnliche_schluessel_verteilen_sich() {
        // Kennzeichen und Rasterpunkte: kaum gleiche untere Bits
        let mut eimer = vec![0; 4096];
        for i in 0..2048 {
            eimer[hash(format!("-K{i}")) as usize % 4096] += 1;
        }
        assert!(eimer.iter().max() < Some(&10), "{:?}", eimer.iter().max());
        let mut eimer = vec![0; 4096];
        for i in 0..2048 {
            eimer[hash(Punkt::mm(5 * (i % 64), 5 * (i / 64))) as usize % 4096] += 1;
        }
        assert!(eimer.iter().max() < Some(&10), "{:?}", eimer.iter().max());
    }

    #[test]
    fn texte_mit_anderer_laenge_sind_verschieden() {
        assert_ne!(hash("a"), hash("a\0"));
        assert_ne!(hash(("ab", "c")), hash(("a", "bc")));
    }

    #[test]
    fn parallel_behaelt_die_reihenfolge() {
        let zahlen: Vec<u32> = (0..101).collect();
        let doppelt: Vec<u32> = zahlen.iter().map(|z| z * 2).collect();
        for lohnt in [false, true] {
            assert_eq!(parallel(&zahlen, lohnt, |z| z * 2), doppelt);
            assert!(parallel(&[], lohnt, |z: &u32| *z).is_empty());
            assert_eq!(beide(lohnt, || 1, || "b"), (1, "b"));
        }
    }
}
