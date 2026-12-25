//! Bauteile schieben und drehen; angeschlossene Leitungen gehen mit.

use super::bauteile::{ende_ziehen, vereinfachen};
use super::*;

/// Ein laufendes Verschieben (Maus oder Pfeiltasten). Merkt sich den Stand beim
/// Start: Jeder Schritt rechnet von dort aus. So bleibt nichts hängen, woran das
/// Bauteil nur vorbeikommt.
#[derive(Debug, Clone)]
pub struct Verschiebung {
    id: Id,
    start: (Lage, Vec<Leitung>),
    /// Stand nach dem letzten Schritt
    ergebnis: (Lage, Vec<Leitung>),
}

impl Verschiebung {
    pub fn bauteil(&self) -> Id {
        self.id
    }

    /// Wie viele Leitungen sind weggefallen, weil sich die Anschlüsse jetzt berühren?
    pub fn weggefallen(&self) -> usize {
        self.start.1.len().saturating_sub(self.ergebnis.1.len())
    }
}

impl Projekt {
    /// Bauteil um 90° weiterdrehen. Angeschlossene Leitungen gehen mit.
    pub fn bauteil_drehen(&mut self, id: Id) -> Result<(), Fehler> {
        let vorher = self.pin_punkte(id);
        let t = self.bauteil_mut(id)?;
        t.lage.drehung = t.lage.drehung.weiter();
        self.leitungen_nachziehen(id, &vorher);
        Ok(())
    }

    /// Bauteil an eine neue Position schieben. Angeschlossene Leitungen gehen mit.
    pub fn bauteil_verschieben(&mut self, id: Id, position: Punkt) -> Result<(), Fehler> {
        let vorher = self.pin_punkte(id);
        self.bauteil_mut(id)?.lage.position = position;
        self.leitungen_nachziehen(id, &vorher);
        Ok(())
    }

    /// Verschieben in mehreren Schritten beginnen, siehe [`Verschiebung`].
    pub fn verschiebung(&self, id: Id) -> Result<Verschiebung, Fehler> {
        let (lage, leitungen) = self.lage_und_leitungen(id)?;
        let stand = (*lage, leitungen.clone());
        Ok(Verschiebung {
            id,
            start: stand.clone(),
            ergebnis: stand,
        })
    }

    /// Nächster Schritt: Bauteil nach `ziel`, gerechnet ab dem Start.
    /// Wurde dazwischen etwas anderes geändert (Drehen, Rückgängig …), beginnt
    /// das Verschieben ab dem jetzigen Stand neu.
    pub fn bauteil_ziehen(&mut self, v: &mut Verschiebung, ziel: Punkt) -> Result<(), Fehler> {
        let (lage, leitungen) = self.lage_und_leitungen(v.id)?;
        if lage.position == ziel {
            return Ok(());
        }
        if *lage != v.ergebnis.0 || *leitungen != v.ergebnis.1 {
            v.start = (*lage, leitungen.clone());
        }
        self.bauteil_mut(v.id)?.lage = v.start.0;
        if let Some(b) = self.blatt_von_bauteil(v.id) {
            angleichen(&mut b.leitungen, &v.start.1);
        }
        self.bauteil_verschieben(v.id, ziel)?;
        let (lage, leitungen) = self.lage_und_leitungen(v.id)?;
        v.ergebnis.0 = *lage;
        angleichen(&mut v.ergebnis.1, leitungen);
        Ok(())
    }

    fn lage_und_leitungen(&self, id: Id) -> Result<(&Lage, &Vec<Leitung>), Fehler> {
        self.blaetter
            .iter()
            .find_map(|b| {
                let t = b.bauteile.iter().find(|t| t.id == id)?;
                Some((&t.lage, &b.leitungen))
            })
            .ok_or(Fehler::BauteilUnbekannt(id))
    }

    fn blatt_von_bauteil(&mut self, id: Id) -> Option<&mut Blatt> {
        self.blaetter
            .iter_mut()
            .find(|b| b.bauteile.iter().any(|t| t.id == id))
    }

    /// Absolute Positionen aller Pins eines Bauteils.
    pub(super) fn pin_punkte(&self, id: Id) -> Vec<Punkt> {
        self.bauteil_nach_id(id)
            .map(|t| self.pin_punkte_von(t).collect())
            .unwrap_or_default()
    }

    fn pin_punkte_von(&self, t: &Bauteil) -> impl Iterator<Item = Punkt> {
        let pins = self.symbole.get(&t.symbol).map(|s| s.pins.as_slice());
        let lage = t.lage;
        pins.unwrap_or_default()
            .iter()
            .map(move |p| lage.anwenden(p.position))
    }

    /// Leitungsenden, die auf einem alten Pin lagen, zum neuen Pin ziehen.
    /// Damit die Leitung rechtwinklig bleibt, kommt bei Bedarf ein Knick dazu.
    /// Liegt dort auch der Pin eines anderen Bauteils, bleibt die Leitung bei ihm.
    fn leitungen_nachziehen(&mut self, id: Id, vorher: &[Punkt]) {
        let nachher = self.pin_punkte(id);
        let mut wege: Vec<(Punkt, Punkt)> = vorher
            .iter()
            .zip(&nachher)
            .filter(|(a, b)| a != b)
            .map(|(a, b)| (*a, *b))
            .collect();
        if wege.is_empty() {
            return;
        }
        let Some(nr) = self
            .blaetter
            .iter()
            .position(|b| b.bauteile.iter().any(|t| t.id == id))
        else {
            return;
        };
        for t in self.blaetter[nr].bauteile.iter().filter(|t| t.id != id) {
            for fremd in self.pin_punkte_von(t) {
                wege.retain(|(a, _)| *a != fremd);
            }
        }
        let mut ohne_laenge = Vec::new();
        for l in &mut self.blaetter[nr].leitungen {
            let n = l.punkte.len();
            // Ziel für Anfang und Ende (vor dem Ändern bestimmen)
            let ziel = |p: Punkt| wege.iter().find(|(a, _)| *a == p).map(|(_, b)| *b);
            let (anfang, ende) = (ziel(l.punkte[0]), ziel(l.punkte[n - 1]));
            if let Some(b) = ende {
                l.punkte = ende_ziehen(&l.punkte, b);
            }
            if let Some(b) = anfang {
                let mut umgedreht: Vec<Punkt> = l.punkte.iter().rev().copied().collect();
                umgedreht = ende_ziehen(&umgedreht, b);
                l.punkte = umgedreht.into_iter().rev().collect();
            }
            if anfang.is_some() || ende.is_some() {
                l.punkte = vereinfachen(&l.punkte);
                // Nie weniger als 2 Punkte (sonst ist die Leitung kaputt)
                if l.punkte.len() == 1 {
                    l.punkte.push(l.punkte[0]);
                    ohne_laenge.push(l.id);
                }
            }
        }
        for l in ohne_laenge {
            self.leitung_ohne_laenge_entfernen(nr, l);
        }
    }

    /// Eine Leitung der Länge 0 ist unsichtbar: weg damit, weil sich die
    /// Anschlüsse direkt berühren. Nur wenn sie doch etwas verbindet (Pin mitten
    /// auf einer anderen Leitung), bleibt sie als Verbindungspunkt.
    fn leitung_ohne_laenge_entfernen(&mut self, nr: usize, leitung: Id) {
        let blatt = self.blaetter[nr].id;
        let vorher = self.verbindungen(blatt);
        let alt = self.blaetter[nr].leitungen.clone();
        self.blaetter[nr].leitungen.retain(|l| l.id != leitung);
        if self.verbindungen(blatt) != vorher {
            self.blaetter[nr].leitungen = alt;
        }
    }
}

/// `ziel` gleich `quelle` machen. Beim Ziehen ändern sich nur wenige Leitungen,
/// deshalb werden nur diese kopiert.
fn angleichen(ziel: &mut Vec<Leitung>, quelle: &[Leitung]) {
    ziel.truncate(quelle.len());
    for (z, q) in ziel.iter_mut().zip(quelle) {
        if z != q {
            z.clone_from(q);
        }
    }
    ziel.extend_from_slice(&quelle[ziel.len()..]);
}
