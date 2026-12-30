//! Rückgängig / Wiederholen für ein ganzes Projekt, sparsam mit Speicher.
//!
//! Zwischen zwei Schritten ändert sich meist nur ein Blatt. Gleiche Blätter
//! liegen darum nur einmal im Speicher:
//!
//! ```text
//!  Schritt 1:  Blatt 1 ─┐  Blatt 2   Blatt 3 ─┐
//!  Schritt 2:  Blatt 1 ─┘  Blatt 2*  Blatt 3 ─┘     (* = geändert, eigene Kopie)
//! ```

use std::sync::Arc;

use ecad_core::{Blatt, Id, Projekt};

use crate::Verlauf;

/// Ein gemerkter Stand: Blätter geteilt mit dem Nachbar-Stand.
#[derive(Debug, Clone)]
struct Stand {
    /// Projekt ohne Blätter
    rest: Projekt,
    blaetter: Vec<Arc<Blatt>>,
}

impl Stand {
    /// Blatt nach Id: meist an derselben Stelle, nach dem Sortieren woanders.
    fn blatt(&self, stelle: usize, id: Id) -> Option<&Arc<Blatt>> {
        let hier = self.blaetter.get(stelle).filter(|b| b.id == id);
        hier.or_else(|| self.blaetter.iter().find(|b| b.id == id))
    }

    /// Stand merken. Blätter, die in `nachbar` gleich sind, werden geteilt
    /// statt kopiert.
    fn neu(projekt: &Projekt, nachbar: Option<&Stand>) -> Stand {
        let mut rest = projekt.clone();
        let blaetter = std::mem::take(&mut rest.blaetter)
            .into_iter()
            .enumerate()
            .map(|(i, blatt)| {
                nachbar
                    .and_then(|n| n.blatt(i, blatt.id))
                    .filter(|alt| ***alt == blatt)
                    .cloned()
                    .unwrap_or_else(|| Arc::new(blatt))
            })
            .collect();
        Stand { rest, blaetter }
    }

    /// Kurztext: Was ist in `neu` anders? Geteilte Blätter sind gleich: Sie
    /// kommen leer in den Vergleich, nur ihre Reihenfolge zählt noch.
    fn unterschied(&self, neu: &Stand) -> String {
        let nur_eigene = |a: &Stand, b: &Stand| {
            let mut p = a.rest.clone();
            let gleich = |x: &Arc<Blatt>| b.blaetter.iter().any(|y| Arc::ptr_eq(x, y));
            let kopie = |x: &Arc<Blatt>| match gleich(x) {
                true => Blatt::leer(x.id, ""),
                false => Blatt::clone(x),
            };
            p.blaetter = a.blaetter.iter().map(kopie).collect();
            p
        };
        ecad_core::vergleich::kurz(&nur_eigene(self, neu), &nur_eigene(neu, self))
    }

    fn als_projekt(self) -> Projekt {
        let mut projekt = self.rest;
        let blaetter = self.blaetter.into_iter();
        projekt.blaetter = blaetter.map(Arc::unwrap_or_clone).collect();
        projekt
    }
}

/// Wie `Verlauf<Projekt>`, aber gleiche Blätter nur einmal im Speicher.
#[derive(Debug, Clone, Default)]
pub struct ProjektVerlauf {
    verlauf: Verlauf<Stand>,
}

impl ProjektVerlauf {
    pub fn neu() -> Self {
        Self::default()
    }

    /// VOR einer Änderung aufrufen: Stand merken. Löscht "Wiederholen".
    pub fn merken(&mut self, projekt: &Projekt) {
        let stand = Stand::neu(projekt, self.verlauf.letzter());
        self.verlauf.merken(&stand);
    }

    /// Einen Schritt zurück. `false`, wenn nichts da ist.
    pub fn rueckgaengig(&mut self, projekt: &mut Projekt) -> bool {
        let Some(ziel) = self.verlauf.letzter() else {
            return false;
        };
        let mut stand = Stand::neu(projekt, Some(ziel));
        let ok = self.verlauf.rueckgaengig(&mut stand);
        *projekt = stand.als_projekt();
        ok
    }

    /// Einen Schritt wieder vor. `false`, wenn nichts da ist.
    pub fn wiederholen(&mut self, projekt: &mut Projekt) -> bool {
        let Some(ziel) = self.verlauf.naechster() else {
            return false;
        };
        let mut stand = Stand::neu(projekt, Some(ziel));
        let ok = self.verlauf.wiederholen(&mut stand);
        *projekt = stand.als_projekt();
        ok
    }

    /// Was die letzten Schritte geändert haben, neuester zuerst, z. B. "-K1 verschoben".
    pub fn schritte(&self, jetzt: &Projekt, hoechstens: usize) -> Vec<String> {
        let staende = self.verlauf.staende();
        let jetzt = Stand::neu(jetzt, staende.last());
        let mut neu = &jetzt;
        let mut texte = Vec::new();
        for alt in staende.iter().rev().take(hoechstens) {
            texte.push(alt.unterschied(neu));
            neu = alt;
        }
        texte
    }

    pub fn kann_zurueck(&self) -> bool {
        self.verlauf.kann_zurueck()
    }

    pub fn kann_vor(&self) -> bool {
        self.verlauf.kann_vor()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecad_core::Punkt;

    #[test]
    fn zurueck_und_vor_wie_beim_einfachen_verlauf() {
        let mut p = ecad_lib::messplan::grosser_plan(4, 4);
        let (mut neu, mut alt) = (ProjektVerlauf::neu(), Verlauf::neu());
        // Blätter ändern, anlegen, löschen
        for schritt in 0..6 {
            neu.merken(&p);
            alt.merken(&p);
            match schritt {
                2 => drop(p.blatt_anlegen("Neu")),
                4 => drop(p.blaetter.remove(1)),
                _ => {
                    let b = p.blaetter[schritt % 3].id;
                    p.leitung_ziehen(b, &[Punkt::mm(1, 1), Punkt::mm(9, 1)])
                        .unwrap();
                }
            }
        }
        let mut q = p.clone();
        for zurueck in [true, true, true, false, false, true, true, true, true, true] {
            let (a, b) = if zurueck {
                (neu.rueckgaengig(&mut p), alt.rueckgaengig(&mut q))
            } else {
                (neu.wiederholen(&mut p), alt.wiederholen(&mut q))
            };
            assert_eq!(a, b);
            assert_eq!(p, q);
            assert_eq!(neu.kann_zurueck(), alt.kann_zurueck());
            assert_eq!(neu.kann_vor(), alt.kann_vor());
        }
        assert!(!neu.rueckgaengig(&mut p));
    }

    #[test]
    fn schritte_mit_text() {
        let mut p = ecad_lib::messplan::grosser_plan(3, 4);
        let mut v = ProjektVerlauf::neu();
        v.merken(&p);
        p.blatt_anlegen("Neu");
        v.merken(&p);
        let b = p.blaetter[0].id;
        p.text_setzen(b, Punkt::mm(5, 5), "Hallo", ecad_core::texte::TEXT_HOEHE)
            .unwrap();
        assert_eq!(v.schritte(&p, 9), ["Text „Hallo“ neu", "Blatt „Neu“ neu"]);
        assert_eq!(v.schritte(&p, 1).len(), 1);
        v.merken(&p);
        p.blatt_verschieben(b, 3).unwrap();
        assert_eq!(v.schritte(&p, 1), ["Reihenfolge der Blätter geändert"]);
        v.merken(&p);
        p.blatt_loeschen(b).unwrap();
        assert!(v.schritte(&p, 1)[0].ends_with("gelöscht"));
    }

    #[test]
    fn gleiche_blaetter_nur_einmal_im_speicher() {
        let mut p = ecad_lib::messplan::grosser_plan(3, 4);
        let mut v = ProjektVerlauf::neu();
        v.merken(&p);
        let b = p.blaetter[1].id;
        p.leitung_ziehen(b, &[Punkt::mm(1, 1), Punkt::mm(9, 1)])
            .unwrap();
        let eins = v.verlauf.letzter().unwrap().clone();
        v.merken(&p);
        let zwei = v.verlauf.letzter().unwrap();
        let geteilt: Vec<bool> = eins
            .blaetter
            .iter()
            .zip(&zwei.blaetter)
            .map(|(a, b)| Arc::ptr_eq(a, b))
            .collect();
        assert_eq!(geteilt, [true, false, true]);
        // Auch nach dem Sortieren und Löschen
        let zwei = zwei.clone();
        p.blatt_verschieben(b, 1).unwrap();
        p.blatt_loeschen(p.blaetter[2].id).unwrap();
        v.merken(&p);
        let drei = v.verlauf.letzter().unwrap();
        assert!(Arc::ptr_eq(&drei.blaetter[0], &zwei.blaetter[1]));
        assert!(Arc::ptr_eq(&drei.blaetter[1], &zwei.blaetter[0]));
    }
}
