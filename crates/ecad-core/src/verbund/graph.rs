//! Graph für den Verbund: Netze, Potenziale und Unterbrechungspunkte als
//! nummerierte Knoten. Zahlen statt Texte, damit große Pläne schnell gehen.
//!
//! ```text
//!  0 … P-1        Potenziale (sortiert)
//!  P … P+U-1      Unterbrechungspunkte (sortiert)
//!  danach         Netze, Blatt für Blatt
//! ```

use std::collections::{BTreeMap, VecDeque};

use crate::modell::Projekt;
use crate::netze::{Netz, Netzliste, klemmen_netze};
use crate::schnell::SchnellMap;

/// Was hinter einer Knotennummer steckt.
#[derive(Debug, Clone, Copy)]
pub(super) enum Knoten<'a> {
    Potenzial(&'a str),
    Unterbrechung(&'a str),
    /// (Blattindex ab 0, Netz)
    Netz(usize, &'a Netz),
}

/// Weg zwischen zwei Potenzialen.
pub(super) struct Weg<'a> {
    pub von: &'a str,
    pub nach: &'a str,
    /// Knoten auf dem Weg, ohne `nach`
    pub knoten: Vec<Knoten<'a>>,
    /// Klemmen auf dem Weg
    pub klemmen: Vec<&'a str>,
}

/// Nachbar eines Knotens und die Klemme dazwischen.
type Kante<'a> = (usize, Option<&'a str>);

pub(super) struct Graph<'a> {
    knoten: Vec<Knoten<'a>>,
    /// Potenziale stehen vorne in `knoten`
    potenziale: usize,
    kanten: Vec<Vec<Kante<'a>>>,
}

/// Namen sortiert, jeder einmal.
fn sortiert<'a>(namen: impl Iterator<Item = &'a String>) -> Vec<&'a str> {
    let mut v: Vec<&str> = namen.map(String::as_str).collect();
    v.sort_unstable();
    v.dedup();
    v
}

impl<'a> Graph<'a> {
    /// Graph aufbauen aus den Netzlisten aller Blätter.
    pub fn neu(projekt: &'a Projekt, netze: &'a [Netzliste]) -> Graph<'a> {
        let alle = || netze.iter().flat_map(|l| &l.netze);
        let pot = sortiert(alle().flat_map(|n| &n.potenziale));
        let unt = sortiert(alle().flat_map(|n| &n.unterbrechungen));
        let nummern = |namen: &[&'a str], ab: usize| -> SchnellMap<&'a str, usize> {
            namen.iter().copied().zip(ab..).collect()
        };
        let pot_nr = nummern(&pot, 0);
        let unt_nr = nummern(&unt, pot.len());
        let mut knoten: Vec<Knoten> = pot.iter().map(|p| Knoten::Potenzial(p)).collect();
        knoten.extend(unt.iter().map(|u| Knoten::Unterbrechung(u)));
        let mut g = Graph {
            potenziale: pot.len(),
            kanten: vec![Vec::new(); knoten.len()],
            knoten,
        };
        for (i, (blatt, liste)) in projekt.blaetter.iter().zip(netze).enumerate() {
            let start = g.knoten.len();
            for n in &liste.netze {
                let k = g.knoten.len();
                g.knoten.push(Knoten::Netz(i, n));
                g.kanten.push(Vec::new());
                for p in &n.potenziale {
                    g.verbinden(k, pot_nr[p.as_str()], None);
                }
                for u in &n.unterbrechungen {
                    g.verbinden(k, unt_nr[u.as_str()], None);
                }
            }
            // Klemmen leiten durch
            for (t, symbol, pins) in klemmen_netze(projekt, blatt, Some(liste)) {
                if !symbol.verbunden.is_empty() {
                    continue;
                }
                let mut seiten: Vec<usize> = pins.into_iter().flatten().collect();
                seiten.sort_unstable_by_key(|nr| &liste.netze[*nr].name);
                seiten.dedup();
                for paar in seiten.windows(2) {
                    g.verbinden(start + paar[0], start + paar[1], Some(&t.kennzeichen));
                }
            }
        }
        g
    }

    fn verbinden(&mut self, a: usize, b: usize, klemme: Option<&'a str>) {
        self.kanten[a].push((b, klemme));
        self.kanten[b].push((a, klemme));
    }

    pub fn anzahl(&self) -> usize {
        self.knoten.len()
    }

    pub fn knoten(&self, nr: usize) -> Knoten<'a> {
        self.knoten[nr]
    }

    pub fn nachbarn(&self, nr: usize) -> impl Iterator<Item = usize> + '_ {
        self.kanten[nr].iter().map(|(n, _)| *n)
    }

    /// Nummer eines Potenzials.
    pub fn potenzial(&self, name: &str) -> Option<usize> {
        self.knoten[..self.potenziale]
            .iter()
            .position(|k| matches!(k, Knoten::Potenzial(p) if *p == name))
    }

    /// Kürzeste Wege zwischen verbundenen Potenzialen, ohne durch ein drittes
    /// zu gehen. Jedes Paar einmal, sortiert nach Namen.
    pub fn wege(&self) -> Vec<Weg<'a>> {
        let mut alle = Vec::new();
        // Von wo kam die Suche `runde` zu diesem Knoten? (Runde, Vorgänger, Klemme)
        let mut von: Vec<(usize, usize, Option<&str>)> = vec![(usize::MAX, 0, None); self.anzahl()];
        for start in 0..self.potenziale {
            von[start] = (start, start, None);
            let mut offen = VecDeque::from([start]);
            let mut ziele = BTreeMap::new();
            while let Some(k) = offen.pop_front() {
                if k < self.potenziale && k != start {
                    if k > start {
                        ziele.insert(k, self.weg(&von, start, k));
                    }
                    continue; // nicht durch ein anderes Potenzial hindurch
                }
                for &(n, klemme) in &self.kanten[k] {
                    if von[n].0 != start {
                        von[n] = (start, k, klemme);
                        offen.push_back(n);
                    }
                }
            }
            alle.extend(ziele.into_values());
        }
        alle
    }

    /// Weg von `start` nach `ziel` aus den gemerkten Vorgängern.
    fn weg(&self, von: &[(usize, usize, Option<&'a str>)], start: usize, ziel: usize) -> Weg<'a> {
        let name = |nr: usize| match self.knoten[nr] {
            Knoten::Potenzial(p) => p,
            _ => unreachable!("Wege gehen von Potenzial zu Potenzial"),
        };
        let (mut knoten, mut klemmen) = (Vec::new(), Vec::new());
        let mut hier = ziel;
        while hier != start {
            let (_, vorher, klemme) = von[hier];
            knoten.push(self.knoten[vorher]);
            klemmen.extend(klemme);
            hier = vorher;
        }
        knoten.reverse();
        klemmen.reverse();
        Weg {
            von: name(start),
            nach: name(ziel),
            knoten,
            klemmen,
        }
    }
}
