//! Verbund: Netze im ganzen Projekt durchverbunden, über Klemmen und Blätter.
//!
//! `netzliste` rechnet je Blatt und trennt an Klemmen (innen/außen). Für die
//! Sicherheit zählt, was wirklich leitend verbunden ist:
//!
//! ```text
//!   L1 ──── [-X1:1] ──── U1 ┄┄(Blatt 2)┄┄ U1 ──── N      = Kurzschluss!
//! ```
//!
//! Verbunden wird über:
//! - gleiches Potenzial und gleichnamige Unterbrechungspunkte (auch über Blätter),
//! - Klemmen: alle Anschlüsse einer Klemme (Annahme: Durchgangsklemme).
//!   Hat das Symbol eigene `verbunden`-Gruppen, gelten nur diese.
//!
//! Kontakte und Geräte leiten hier nicht: Ein Kurzschluss, der erst durch einen
//! geschlossenen Schalter entsteht, wird NICHT gefunden. Nur ein Hilfsmittel.

use std::collections::BTreeSet;

use crate::modell::Projekt;
use crate::netze::{Netzliste, alle_netzlisten};
use crate::schnell::SchnellSet;

mod graph;
use graph::{Graph, Knoten};

/// Wie zwei verbundene Potenziale zueinander stehen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verhaeltnis {
    /// Verschiedene Potenziale: Kurzschluss
    Kurzschluss,
    /// Zweige einer Versorgung, z. B. "L+" und "4L+"
    Zweig,
    /// Minus an PE: geerdeter Steuerstromkreis (PELV)
    Erdung,
}

/// "4L+" → "L+", "2M" → "M". `None`, wenn es kein Zweig-Name ist.
/// ("12V+" ist kein Zweig von "24V+", das sind zwei Spannungen!)
fn zweig(name: &str) -> Option<&str> {
    let rest = name.trim_start_matches(|c: char| c.is_ascii_digit());
    ["L+", "L-", "M"].contains(&rest).then_some(rest)
}

fn ist_minus(name: &str) -> bool {
    matches!(zweig(name), Some("L-" | "M")) || ["24V-", "0V", "GND"].contains(&name)
}

/// Zwei Potenziale vergleichen, die im Plan verbunden sind.
pub fn verhaeltnis(a: &str, b: &str) -> Verhaeltnis {
    if zweig(a).is_some() && zweig(a) == zweig(b) {
        Verhaeltnis::Zweig
    } else if (a == "PE" && ist_minus(b)) || (b == "PE" && ist_minus(a)) {
        Verhaeltnis::Erdung
    } else {
        Verhaeltnis::Kurzschluss
    }
}

/// Ein Befund: verbundene Potenziale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerbundBefund {
    /// true = Kurzschluss (Fehler), false = nur Warnung
    pub kurzschluss: bool,
    /// Blattnummer ab 1, `None` = über mehrere Blätter
    pub blatt: Option<usize>,
    pub text: String,
}

/// Verbundene Potenziale im ganzen Projekt. Kurzschlüsse zuerst.
pub fn pruefen(projekt: &Projekt) -> Vec<VerbundBefund> {
    pruefen_mit(projekt, &alle_netzlisten(projekt))
}

/// Wie `pruefen`, mit schon berechneten Netzlisten aller Blätter.
pub fn pruefen_mit(projekt: &Projekt, netze: &[Netzliste]) -> Vec<VerbundBefund> {
    let g = Graph::neu(projekt, netze);
    let mut kurz = Vec::new();
    let mut warnungen = Vec::new();
    // Zweige sammeln, damit nicht jedes Paar einzeln gemeldet wird
    let mut zweige: Vec<BTreeSet<String>> = Vec::new();
    for weg in g.wege() {
        let (a, b, knoten, klemmen) = (weg.von, weg.nach, weg.knoten, weg.klemmen);
        let blaetter: BTreeSet<usize> = knoten
            .iter()
            .filter_map(|k| match k {
                Knoten::Netz(nr, _) => Some(*nr + 1),
                _ => None,
            })
            .collect();
        let blatt = (blaetter.len() == 1).then(|| *blaetter.first().expect("eins"));
        let mut ueber: Vec<String> = Vec::new();
        if !klemmen.is_empty() {
            ueber.push(format!("Klemme {}", klemmen.join(", ")));
        }
        for k in &knoten {
            if let Knoten::Unterbrechung(u) = k {
                ueber.push(format!("Unterbrechung {u}"));
            }
        }
        if blaetter.len() > 1 {
            let nr: Vec<String> = blaetter.iter().map(usize::to_string).collect();
            ueber.push(format!("Blatt {}", nr.join(", ")));
        }
        let weg = if ueber.is_empty() {
            String::new()
        } else {
            format!(" über {}", ueber.join(", "))
        };
        match verhaeltnis(a, b) {
            Verhaeltnis::Kurzschluss => kurz.push(VerbundBefund {
                kurzschluss: true,
                blatt,
                text: format!("KURZSCHLUSS: {a} und {b} verbunden{weg} (sicherheitsrelevant)"),
            }),
            Verhaeltnis::Erdung => warnungen.push(VerbundBefund {
                kurzschluss: false,
                blatt,
                text: format!(
                    "{a} und {b} verbunden{weg}: nur richtig, wenn der Steuerstromkreis \
                         geerdet sein soll (PELV), bitte prüfen"
                ),
            }),
            Verhaeltnis::Zweig => {
                // Gruppen mit einem gemeinsamen Namen zusammenlegen
                let mut gruppe = BTreeSet::from([a.to_string(), b.to_string()]);
                zweige.retain(|z| {
                    let getrennt = z.is_disjoint(&gruppe);
                    if !getrennt {
                        gruppe.extend(z.iter().cloned());
                    }
                    getrennt
                });
                zweige.push(gruppe);
            }
        }
    }
    for liste in zweige {
        let liste: Vec<String> = liste.into_iter().collect();
        warnungen.push(VerbundBefund {
            kurzschluss: false,
            blatt: None,
            text: format!(
                "{} sind verbunden: richtig bei Zweigen eines Netzteils, \
                 falsch bei getrennten Netzteilen, bitte prüfen",
                liste.join(", ")
            ),
        });
    }
    kurz.extend(warnungen);
    kurz
}

/// Netze, die zum Schutzleiter PE gehören: direkt oder hinter Klemmen und
/// Unterbrechungspunkten. Netze mit einem anderen Potenzial (z. B. geerdetes L-)
/// zählen nicht dazu. Ergebnis: (Blattnummer ab 1, Netzname).
pub fn schutzleiter_netze(projekt: &Projekt) -> BTreeSet<(usize, String)> {
    schutzleiter_netze_mit(projekt, &alle_netzlisten(projekt))
        .into_iter()
        .map(|(nr, name)| (nr, name.to_string()))
        .collect()
}

/// Wie `schutzleiter_netze`, mit schon berechneten Netzlisten aller Blätter.
pub fn schutzleiter_netze_mit<'a>(
    projekt: &'a Projekt,
    alle: &'a [Netzliste],
) -> SchnellSet<(usize, &'a str)> {
    let g = Graph::neu(projekt, alle);
    let mut netze = SchnellSet::default();
    let Some(anfang) = g.potenzial("PE") else {
        return netze;
    };
    let mut gesehen = vec![false; g.anzahl()];
    let mut offen = vec![anfang];
    while let Some(k) = offen.pop() {
        for n in g.nachbarn(k) {
            if std::mem::replace(&mut gesehen[n], true) {
                continue;
            }
            match g.knoten(n) {
                Knoten::Potenzial(_) => continue,
                Knoten::Netz(blatt, netz) => {
                    // Netz mit einem fremden Potenzial: nicht weiter
                    let pot = &netz.potenziale;
                    if !pot.is_empty() && !pot.iter().any(|p| p == "PE") {
                        continue;
                    }
                    netze.insert((blatt + 1, netz.name.as_str()));
                }
                Knoten::Unterbrechung(_) => {}
            }
            offen.push(n);
        }
    }
    netze
}

#[cfg(test)]
mod tests;
