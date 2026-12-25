//! DRC/ERC (Etappe P5): Prüfregeln für die Platine.
//!
//! DRC (Design Rule Check) = Geometrie: Kurzschluss, Abstand, Luft- und
//! Kriechstrecken bei Spannung, Breite, Rand, Via.
//! ERC (Electrical Rule Check) = Netze: offene Verbindungen, Netz mit nur einem
//! Anschluss, Bahn mit unbekanntem Netz.
//!
//! Hilfsmittel: Ein leerer Bericht heißt nicht, dass die Platine sicher ist.

use std::collections::BTreeMap;

use ecad_core::{Platine, Punkt};

use crate::geometrie::{Geo, abstand, abstand_zum_rand, kasten, mm, naechster_ort, nahe_paare};
use crate::isolation::{forderung, groesste_forderung};
use crate::kupfer::{Element, formen};
use crate::luftlinien;
use crate::platzieren::{Platzfehler, index_von, platzierung_pruefen};

/// Wie schlimm ist ein Befund?
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Schwere {
    /// Platine so nicht bauen
    Fehler,
    /// Prüfen, kann gewollt sein
    Warnung,
}

/// Art des Befunds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Art {
    Kurzschluss,
    Abstand,
    /// Luft-/Kriechstrecke bei Spannung zu klein
    Isolation,
    Breite,
    Rand,
    Via,
    Platzierung,
    Offen,
    Einzeln,
    Netz,
}

/// Ein Ergebnis der Prüfung.
#[derive(Debug, Clone, PartialEq)]
pub struct Befund {
    pub schwere: Schwere,
    pub art: Art,
    pub text: String,
    /// Stelle auf der Platine (für die Markierung)
    pub ort: Option<Punkt>,
}

fn befund(schwere: Schwere, art: Art, text: String, ort: Option<Punkt>) -> Befund {
    Befund {
        schwere,
        art,
        text,
        ort,
    }
}

/// Lesbarer Name eines Kupfer-Elements.
fn name(platine: &Platine, e: Element) -> String {
    match e {
        Element::Pad(t, p) => {
            let teil = &platine.teile[t];
            let nr = platine
                .footprint_von(teil)
                .map(|f| f.pads[p].nummer.clone())
                .unwrap_or_default();
            format!("{}:{nr}", teil.kennzeichen)
        }
        Element::Bahn(i) => format!("Bahn {}", i + 1),
        Element::Via(i) => format!("Via {}", i + 1),
        Element::Flaeche(i) => format!("Fläche {}", i + 1),
    }
}

/// Alle Prüfungen. Fehler zuerst, dann Warnungen.
pub fn pruefen(platine: &Platine) -> Vec<Befund> {
    let mut liste = Vec::new();
    kupfer_pruefen(platine, &mut liste);
    bahnen_pruefen(platine, &mut liste);
    vias_pruefen(platine, &mut liste);
    platz_pruefen(platine, &mut liste);
    netze_pruefen(platine, &mut liste);
    liste.sort_by_key(|b| b.schwere);
    liste
}

/// Kurzschluss, Abstand und Rand für alle Kupfer-Elemente.
fn kupfer_pruefen(platine: &Platine, liste: &mut Vec<Befund>) {
    let r = &platine.regeln;
    let soll = r.abstand.als_mm();
    let f = formen(platine);
    // Nur Paare messen, die näher sind als der größte geforderte Abstand
    let kaesten: Vec<_> = f.iter().map(|(_, form)| kasten(&form.art)).collect();
    for (i, j) in nahe_paare(&kaesten, groesste_forderung(platine).max(soll)) {
        let ((ei, a), (ej, b)) = (&f[i], &f[j]);
        if a.netz == b.netz || a.netz.is_empty() || b.netz.is_empty() {
            continue;
        }
        // Flächen halten den Abstand von selbst (Aussparung beim Ausgeben)
        if matches!(ei, Element::Flaeche(_)) || matches!(ej, Element::Flaeche(_)) {
            continue;
        }
        // Spannung: Luft- und Kriechstrecke (siehe `isolation`)
        let hv = forderung(platine, &a.netz, &b.netz);
        // Pads im selben Footprint: Abstand legt der Footprint fest,
        // bei Spannung trotzdem als Warnung melden
        let gleiches_teil =
            matches!((ei, ej), (Element::Pad(ti, _), Element::Pad(tj, _)) if ti == tj);
        if gleiches_teil && hv.is_none() {
            continue;
        }
        if !a.lagen.iter().any(|l| b.lagen.contains(l)) {
            continue;
        }
        let d = abstand(&a.art, &b.art);
        let grenze = hv.as_ref().map_or(soll, |f| f.mindestabstand.max(soll));
        if d >= grenze - 1e-9 {
            continue;
        }
        let wer = format!("{} / {}", name(platine, *ei), name(platine, *ej));
        let ort = Some(naechster_ort(&a.art, &b.art));
        if let Some(f) = hv.filter(|_| d > 0.0 || gleiches_teil) {
            let art = if f.verstaerkt { ", verstärkt" } else { "" };
            let t = format!(
                "Luft-/Kriechstrecke {d:.2} mm < {:.2} mm ({} V{art}): {wer}",
                f.mindestabstand, f.spannung
            );
            let schwere = if gleiches_teil {
                Schwere::Warnung
            } else {
                Schwere::Fehler
            };
            liste.push(befund(schwere, Art::Isolation, t, ort));
            continue;
        }
        let b = if d <= 0.0 {
            let t = format!("Kurzschluss {wer} ({} + {})", a.netz, b.netz);
            befund(Schwere::Fehler, Art::Kurzschluss, t, ort)
        } else {
            let t = format!("Abstand {d:.2} mm < {soll:.2} mm: {wer}");
            befund(Schwere::Fehler, Art::Abstand, t, ort)
        };
        liste.push(b);
    }
    // Rand: Kupfer zu nah an der Platinenkante
    let (o, u) = (mm(platine.umriss.0), mm(platine.umriss.1));
    let (min, max) = ((o.0.min(u.0), o.1.min(u.1)), (o.0.max(u.0), o.1.max(u.1)));
    let rand = r.rand.als_mm();
    for (e, form) in f.iter().filter(|(e, _)| !matches!(e, Element::Flaeche(_))) {
        let d = abstand_zum_rand(&form.art, min, max);
        if d < rand - 1e-9 {
            let t = format!(
                "{} nur {d:.2} mm vom Rand (mind. {rand:.2} mm)",
                name(platine, *e)
            );
            let ort = Some(mitte(&form.art));
            liste.push(befund(Schwere::Fehler, Art::Rand, t, ort));
        }
    }
}

/// Ungefähre Mitte einer Form.
fn mitte(g: &Geo) -> Punkt {
    let (x, y) = match g {
        Geo::Feld(a, b) => ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0),
        Geo::Rund(m, _) => *m,
        Geo::Zug(p, _) => p.first().copied().unwrap_or_default(),
    };
    Punkt::mm_f(x, y)
}

/// Bahnbreite: unter Minimum = Fehler, schmaler als Netz-Regel = Warnung.
fn bahnen_pruefen(platine: &Platine, liste: &mut Vec<Befund>) {
    let r = &platine.regeln;
    for (i, b) in platine.bahnen.iter().enumerate() {
        let ort = b.punkte.first().copied();
        let ist = b.breite.als_mm();
        if b.breite < r.min_breite {
            let t = format!(
                "Bahn {} ist {ist:.2} mm breit (mind. {:.2} mm)",
                i + 1,
                r.min_breite.als_mm()
            );
            liste.push(befund(Schwere::Fehler, Art::Breite, t, ort));
        } else if b.breite < r.breite_fuer(&b.netz) {
            let soll = r.breite_fuer(&b.netz).als_mm();
            let t = format!(
                "Bahn {} ({}) {ist:.2} mm, Regel sagt {soll:.2} mm",
                i + 1,
                b.netz
            );
            liste.push(befund(Schwere::Warnung, Art::Breite, t, ort));
        }
    }
}

/// Via: Bohrung und Restring.
fn vias_pruefen(platine: &Platine, liste: &mut Vec<Befund>) {
    let r = &platine.regeln;
    for (i, v) in platine.vias.iter().enumerate() {
        let ort = Some(v.position);
        let bohrung = v.bohrung.als_mm();
        let ring = (v.durchmesser.als_mm() - bohrung) / 2.0;
        if v.bohrung < r.min_bohrung {
            let t = format!("Via {}: Bohrung {bohrung:.2} mm zu klein", i + 1);
            liste.push(befund(Schwere::Fehler, Art::Via, t, ort));
        }
        if ring < r.restring.als_mm() - 1e-9 {
            let t = format!("Via {}: Restring {ring:.2} mm zu schmal", i + 1);
            liste.push(befund(Schwere::Fehler, Art::Via, t, ort));
        }
    }
}

/// Platzierung aus P3: außerhalb und überlappend.
fn platz_pruefen(platine: &Platine, liste: &mut Vec<Befund>) {
    for f in platzierung_pruefen(platine) {
        let k = match &f {
            Platzfehler::Ausserhalb(k) | Platzfehler::Ueberlappung(k, _) => k,
        };
        let ort = index_von(platine, k).map(|i| platine.teile[i].lage.position);
        liste.push(befund(
            Schwere::Fehler,
            Art::Platzierung,
            f.to_string(),
            ort,
        ));
    }
}

/// ERC: offene Verbindungen, Netze mit einem Anschluss, Bahnen ohne Netz.
fn netze_pruefen(platine: &Platine, liste: &mut Vec<Befund>) {
    let netze = platine.netze();
    for l in luftlinien(platine) {
        let halb = |a: ecad_core::Laenge, b: ecad_core::Laenge| ecad_core::Laenge((a.0 + b.0) / 2);
        let ort = Punkt::neu(halb(l.von.x, l.nach.x), halb(l.von.y, l.nach.y));
        let t = format!("Offene Verbindung im Netz {}", l.netz);
        liste.push(befund(Schwere::Warnung, Art::Offen, t, Some(ort)));
    }
    let orte: BTreeMap<_, _> = platine
        .pads()
        .into_iter()
        .map(|p| (p.netz.to_string(), p.position))
        .collect();
    for (netz, pads) in &netze {
        if pads.len() == 1 {
            let t = format!("Netz {netz} hat nur einen Anschluss ({})", pads[0]);
            liste.push(befund(
                Schwere::Warnung,
                Art::Einzeln,
                t,
                orte.get(netz).copied(),
            ));
        }
    }
    for (i, b) in platine.bahnen.iter().enumerate() {
        if !netze.contains_key(&b.netz) {
            let t = format!(
                "Bahn {} gehört zu Netz {}, das es nicht mehr gibt",
                i + 1,
                b.netz
            );
            liste.push(befund(
                Schwere::Warnung,
                Art::Netz,
                t,
                b.punkte.first().copied(),
            ));
        }
    }
}
