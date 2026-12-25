//! Ebenen: Teile des Plans ein- und ausblenden, am Bildschirm und im PDF.
//!
//! Ausblenden ändert den Plan nicht. Netze und Prüfungen rechnen immer mit allem.

use crate::modell::{Id, Projekt};
use crate::netze::Netzliste;
use crate::schnell::SchnellSet;

/// Welche Ebenen sind sichtbar?
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Ebenen {
    pub hauptstrom: bool,
    pub steuerstrom: bool,
    /// Freie Texte und Leitungsdaten (Nummer, Farbe, Querschnitt)
    pub beschriftung: bool,
    /// Querverweise und Kontaktspiegel
    pub querverweise: bool,
}

impl Default for Ebenen {
    fn default() -> Self {
        Ebenen {
            hauptstrom: true,
            steuerstrom: true,
            beschriftung: true,
            querverweise: true,
        }
    }
}

impl Ebenen {
    pub fn alle_an(&self) -> bool {
        *self == Ebenen::default()
    }

    /// Namen der ausgeblendeten Ebenen, z. B. "Steuerstrom, Querverweise".
    pub fn ausgeblendet(&self) -> String {
        [
            (self.hauptstrom, "Hauptstrom"),
            (self.steuerstrom, "Steuerstrom"),
            (self.beschriftung, "Beschriftung"),
            (self.querverweise, "Querverweise"),
        ]
        .into_iter()
        .filter(|(an, _)| !an)
        .map(|(_, n)| n)
        .collect::<Vec<_>>()
        .join(", ")
    }
}

/// Was beim Zeichnen fehlt.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Verborgen {
    /// Bauteile, Leitungen und Schienen
    pub ids: SchnellSet<Id>,
    pub beschriftung: bool,
    pub querverweise: bool,
}

impl Verborgen {
    pub fn ist(&self, id: Id) -> bool {
        self.ids.contains(&id)
    }
}

/// Netzspannung: Außenleiter, Neutralleiter, Schutzleiter.
fn netzpotenzial(p: &str) -> bool {
    matches!(p, "L1" | "L2" | "L3" | "L" | "N" | "PE" | "PEN")
}

fn aussenleiter(p: &str) -> bool {
    matches!(p, "L1" | "L2" | "L3" | "L")
}

/// Berechnen, was ausgeblendet wird. `leistung(symbol)` = true für Symbole, die immer
/// zum Hauptstrom gehören (Motor, Hauptkontakte …).
///
/// Annahme: Hauptstrom ist alles an L1–L3, N, PE oder an einem Leistungs-Symbol.
/// Der Rest ist Steuerstrom.
pub fn verborgen(
    projekt: &Projekt,
    netze: &[Netzliste],
    ebenen: &Ebenen,
    leistung: &dyn Fn(&str) -> bool,
) -> Verborgen {
    let mut v = Verborgen {
        ids: SchnellSet::default(),
        beschriftung: !ebenen.beschriftung,
        querverweise: !ebenen.querverweise,
    };
    if ebenen.hauptstrom && ebenen.steuerstrom {
        return v;
    }
    let sichtbar = |haupt: bool| {
        if haupt {
            ebenen.hauptstrom
        } else {
            ebenen.steuerstrom
        }
    };
    for (blatt, liste) in projekt.blaetter.iter().zip(netze) {
        // Anschlüsse der Leistungs-Symbole auf diesem Blatt
        let mut stark: SchnellSet<(&str, &str)> = SchnellSet::default();
        for t in blatt.bauteile.iter().filter(|t| leistung(&t.symbol)) {
            stark.extend(
                projekt
                    .pins_von(t)
                    .into_iter()
                    .map(|p| (t.kennzeichen.as_str(), p)),
            );
        }
        let mut haupt_leitung: SchnellSet<Id> = SchnellSet::default();
        for n in &liste.netze {
            let haupt = if n.potenziale.is_empty() {
                let mut pins = n.anschluesse.iter();
                pins.any(|a| stark.contains(&(a.kennzeichen.as_str(), a.pin.as_str())))
            } else {
                n.potenziale.iter().any(|p| netzpotenzial(p))
            };
            if haupt {
                haupt_leitung.extend(n.leitungen.iter().copied());
            }
            // Auch Geräte direkt an L1–L3 (z. B. Sicherungen)
            if n.potenziale.iter().any(|p| aussenleiter(p)) || (haupt && n.potenziale.is_empty()) {
                let pins = n.anschluesse.iter();
                stark.extend(pins.map(|a| (a.kennzeichen.as_str(), a.pin.as_str())));
            }
        }
        for t in &blatt.bauteile {
            let haupt = leistung(&t.symbol)
                || projekt
                    .pins_von(t)
                    .iter()
                    .any(|p| stark.contains(&(t.kennzeichen.as_str(), *p)));
            if !sichtbar(haupt) {
                v.ids.insert(t.id);
            }
        }
        for l in &blatt.leitungen {
            if !sichtbar(haupt_leitung.contains(&l.id)) {
                v.ids.insert(l.id);
            }
        }
        for s in &blatt.schienen {
            if !sichtbar(netzpotenzial(&s.potenzial)) {
                v.ids.insert(s.id);
            }
        }
    }
    v
}
