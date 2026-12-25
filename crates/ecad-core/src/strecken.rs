//! Strecken zusammenfassen und Überlappungen finden.
//!
//! Liegen zwei Linien genau übereinander, malt die Grafikkarte sie doppelt:
//! die Kanten werden dunkler und die Linie wirkt dick. Deshalb fassen wir
//! Strecken vor dem Malen zusammen. Bei Leitungen ist Übereinanderliegen
//! außerdem gefährlich (man sieht nur eine Leitung), darum gibt es eine Prüfung.

use std::collections::BTreeMap;

use crate::geometrie::auf_strecke;
use crate::schnell::SchnellMap;
use crate::{Laenge, Punkt};

/// Strecke von a nach b.
pub type Strecke = (Punkt, Punkt);

/// Schlüssel einer waagerechten (true, y) oder senkrechten (false, x) Geraden.
type Gerade = (bool, i64);

/// Waagerecht/senkrecht: Gerade + Intervall (von ≤ bis). Schräg: None.
fn achse(s: Strecke) -> Option<(Gerade, i64, i64)> {
    let (a, b) = s;
    if a.y == b.y && a.x != b.x {
        Some(((true, a.y.0), a.x.0.min(b.x.0), a.x.0.max(b.x.0)))
    } else if a.x == b.x && a.y != b.y {
        Some(((false, a.x.0), a.y.0.min(b.y.0), a.y.0.max(b.y.0)))
    } else {
        None
    }
}

/// Intervall auf einer Geraden wieder als Strecke.
fn als_strecke(g: Gerade, von: i64, bis: i64) -> Strecke {
    if g.0 {
        (
            Punkt::neu(Laenge(von), Laenge(g.1)),
            Punkt::neu(Laenge(bis), Laenge(g.1)),
        )
    } else {
        (
            Punkt::neu(Laenge(g.1), Laenge(von)),
            Punkt::neu(Laenge(g.1), Laenge(bis)),
        )
    }
}

/// Strecken zusammenfassen: überlappende oder anstoßende waagerechte/senkrechte
/// Strecken werden eine; doppelte schräge Strecken bleiben nur einmal.
pub fn vereinigen(strecken: &[Strecke]) -> Vec<Strecke> {
    let mut geraden: BTreeMap<Gerade, Vec<(i64, i64)>> = BTreeMap::new();
    let mut schraeg: Vec<Strecke> = Vec::new();
    for &s in strecken {
        match achse(s) {
            Some((g, von, bis)) => geraden.entry(g).or_default().push((von, bis)),
            None if s.0 == s.1 => {}
            None => {
                // Richtung vereinheitlichen, damit a→b und b→a gleich sind
                let n = if (s.0.x.0, s.0.y.0) <= (s.1.x.0, s.1.y.0) {
                    s
                } else {
                    (s.1, s.0)
                };
                if !schraeg.contains(&n) {
                    schraeg.push(n);
                }
            }
        }
    }
    let mut ergebnis = Vec::new();
    for (g, mut stuecke) in geraden {
        stuecke.sort();
        let mut aktuell = stuecke[0];
        for &(von, bis) in &stuecke[1..] {
            if von <= aktuell.1 {
                aktuell.1 = aktuell.1.max(bis);
            } else {
                ergebnis.push(als_strecke(g, aktuell.0, aktuell.1));
                aktuell = (von, bis);
            }
        }
        ergebnis.push(als_strecke(g, aktuell.0, aktuell.1));
    }
    ergebnis.extend(schraeg);
    ergebnis
}

/// Stellen, an denen Strecken *verschiedener* Gruppen (z. B. Leitungen)
/// übereinanderliegen (mit Länge > 0). Ein Kreuzen oder Berühren zählt nicht.
pub fn ueberlappungen(gruppen: &[Vec<Strecke>]) -> Vec<Strecke> {
    // Gerade → Liste (von, bis, Gruppe)
    let mut geraden: BTreeMap<Gerade, Vec<(i64, i64, usize)>> = BTreeMap::new();
    for (nr, gruppe) in gruppen.iter().enumerate() {
        for &s in gruppe {
            if let Some((g, von, bis)) = achse(s) {
                geraden.entry(g).or_default().push((von, bis, nr));
            }
        }
    }
    let mut ergebnis = Vec::new();
    for (g, stuecke) in geraden {
        for (i, a) in stuecke.iter().enumerate() {
            for b in &stuecke[i + 1..] {
                let (von, bis) = (a.0.max(b.0), a.1.min(b.1));
                if a.2 != b.2 && von < bis {
                    ergebnis.push(als_strecke(g, von, bis));
                }
            }
        }
    }
    ergebnis
}

/// Findet schnell alle Strecken durch einen Punkt, ohne jede einzeln zu prüfen.
/// Waagerechte liegen nach Y geordnet bereit, senkrechte nach X.
#[derive(Debug, Default)]
pub struct StreckenIndex {
    /// Y → (von X, bis X, Nummer)
    waagerecht: SchnellMap<i64, Vec<(i64, i64, usize)>>,
    /// X → (von Y, bis Y, Nummer)
    senkrecht: SchnellMap<i64, Vec<(i64, i64, usize)>>,
    /// Schräge Strecken (selten): werden einzeln geprüft
    schraeg: Vec<(Strecke, usize)>,
}

/// Nummern der Strecken einer Geraden, die über `wert` laufen.
fn auf_achse(
    liste: Option<&Vec<(i64, i64, usize)>>,
    wert: i64,
) -> impl Iterator<Item = usize> + '_ {
    let liste = liste.map(Vec::as_slice).unwrap_or_default();
    liste
        .iter()
        .filter(move |(von, bis, _)| (*von..=*bis).contains(&wert))
        .map(|(_, _, nr)| *nr)
}

impl StreckenIndex {
    /// Strecken mit einer eigenen Nummer (z. B. Index der Leitung).
    pub fn neu(strecken: impl IntoIterator<Item = (Strecke, usize)>) -> StreckenIndex {
        let mut index = StreckenIndex::default();
        for (s, nr) in strecken {
            let ((ax, ay), (bx, by)) = ((s.0.x.0, s.0.y.0), (s.1.x.0, s.1.y.0));
            if ay == by {
                let liste = index.waagerecht.entry(ay).or_default();
                liste.push((ax.min(bx), ax.max(bx), nr));
            } else if ax == bx {
                let liste = index.senkrecht.entry(ax).or_default();
                liste.push((ay.min(by), ay.max(by), nr));
            } else {
                index.schraeg.push((s, nr));
            }
        }
        index
    }

    /// Nummern aller Strecken, auf denen `p` liegt (Enden zählen dazu).
    pub fn bei(&self, p: Punkt) -> impl Iterator<Item = usize> + '_ {
        let (x, y) = (p.x.0, p.y.0);
        let schraeg = self
            .schraeg
            .iter()
            .filter(move |((a, b), _)| auf_strecke(p, *a, *b))
            .map(|(_, nr)| *nr);
        auf_achse(self.waagerecht.get(&y), x)
            .chain(auf_achse(self.senkrecht.get(&x), y))
            .chain(schraeg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_findet_dasselbe_wie_einzeln_pruefen() {
        // Alle Richtungen, auch Länge 0
        let strecken = [
            s(0, 0, 10, 0),
            s(5, 0, 5, 9),
            s(10, 0, 0, 10),
            s(5, 5, 5, 5),
            s(3, 8, 3, 2),
            s(8, 5, 2, 5),
        ];
        let index = StreckenIndex::neu(strecken.iter().copied().zip(0..));
        for x in -1..=11 {
            for y in -1..=11 {
                let p = Punkt::mm(x, y);
                let mut schnell: Vec<usize> = index.bei(p).collect();
                schnell.sort();
                let einzeln: Vec<usize> = (0..strecken.len())
                    .filter(|&i| auf_strecke(p, strecken[i].0, strecken[i].1))
                    .collect();
                assert_eq!(schnell, einzeln, "{p:?}");
            }
        }
    }

    fn s(ax: i64, ay: i64, bx: i64, by: i64) -> Strecke {
        (Punkt::mm(ax, ay), Punkt::mm(bx, by))
    }

    #[test]
    fn ueberlappende_strecken_werden_eine() {
        let v = vereinigen(&[s(0, 0, 10, 0), s(15, 0, 5, 0), s(30, 0, 40, 0)]);
        assert_eq!(v, vec![s(0, 0, 15, 0), s(30, 0, 40, 0)]);
    }

    #[test]
    fn doppelte_schraege_nur_einmal() {
        let v = vereinigen(&[s(0, 0, 5, 5), s(5, 5, 0, 0), s(0, 0, 0, 0)]);
        assert_eq!(v, vec![s(0, 0, 5, 5)]);
    }

    #[test]
    fn senkrecht_und_waagerecht_getrennt() {
        let v = vereinigen(&[s(0, 0, 0, 10), s(0, 0, 10, 0)]);
        assert_eq!(v.len(), 2);
    }

    #[test]
    fn ueberlappung_nur_zwischen_gruppen() {
        let a = vec![s(0, 0, 10, 0), s(10, 0, 10, 10)];
        let b = vec![s(5, 0, 20, 0)];
        let c = vec![s(10, 0, 30, 0)]; // berührt a nur im Punkt 10|0
        assert_eq!(ueberlappungen(&[a.clone(), b]), vec![s(5, 0, 10, 0)]);
        assert!(ueberlappungen(&[a.clone(), c]).is_empty());
        // Innerhalb einer Leitung zählt es nicht
        assert!(ueberlappungen(&[vec![s(0, 0, 10, 0), s(5, 0, 8, 0)]]).is_empty());
    }

    #[test]
    fn kreuzen_ist_keine_ueberlappung() {
        let a = vec![s(0, 5, 10, 5)];
        let b = vec![s(5, 0, 5, 10)];
        assert!(ueberlappungen(&[a, b]).is_empty());
    }
}
