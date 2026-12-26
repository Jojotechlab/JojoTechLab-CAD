//! Querverweise: Übersicht, Prüfung und Zurücksetzen.
//!
//! Querverweise werden automatisch berechnet und können von Hand
//! überschrieben werden (Jojo, 2026-12-18). Diese Übersicht sammelt alle:
//!
//! | Art           | Automatisch                                       |
//! |---------------|---------------------------------------------------|
//! | Kontakt       | wo ist die Spule (z. B. "2.C3")                   |
//! | Unterbrechung | wo geht es weiter (gleicher Name)                 |
//! | Schiene       | woher (links) / wohin (rechts)                    |
//! | Grundriss     | wo steht das Gerät im Stromlaufplan (Modul Haus)  |
//! | Stromlaufplan | wo steht das Gerät im Grundriss (Modul Haus)      |
//!
//! Stand: `Auto`, `Hand` (gleich wie Automatik oder ohne Automatik),
//! `Abweichend` (Hand-Text ≠ Automatik → vielleicht veraltet), `Aus` ("-"),
//! `Fehlt` (Unterbrechung ohne Partner).

use ecad_core::{
    Bauteil, Geraete, Id, Projekt, Punkt, SymbolArt, schienen_verweise, seitenverweis,
};

/// Was für ein Querverweis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerweisArt {
    Kontakt,
    Unterbrechung,
    /// Potenzialschiene, linkes Ende ("woher")
    SchieneLinks,
    /// Potenzialschiene, rechtes Ende ("wohin")
    SchieneRechts,
    /// Teil im Grundriss, das auch im Stromlaufplan steht
    Grundriss,
    /// Teil im Stromlaufplan, das auch im Grundriss steht
    Stromlaufplan,
}

impl VerweisArt {
    pub fn name(self) -> &'static str {
        match self {
            VerweisArt::Kontakt => "Kontakt",
            VerweisArt::Unterbrechung => "Unterbrechung",
            VerweisArt::SchieneLinks => "Schiene links",
            VerweisArt::SchieneRechts => "Schiene rechts",
            VerweisArt::Grundriss => "Grundriss",
            VerweisArt::Stromlaufplan => "Stromlaufplan",
        }
    }
}

/// Stand eines Querverweises.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stand {
    Auto,
    Hand,
    Abweichend,
    Aus,
    Fehlt,
}

impl Stand {
    pub fn name(self) -> &'static str {
        match self {
            Stand::Auto => "automatisch",
            Stand::Hand => "von Hand",
            Stand::Abweichend => "weicht ab",
            Stand::Aus => "ausgeblendet",
            Stand::Fehlt => "fehlt",
        }
    }
}

/// Eine Zeile der Übersicht.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Querverweis {
    pub art: VerweisArt,
    /// Blattnummer (ab 1)
    pub blatt: usize,
    /// Wo das Teil/Schienen-Ende steht, z. B. "3.B4"
    pub ort: String,
    /// Kennzeichen, Name des Unterbrechungspunkts oder Potenzial
    pub name: String,
    /// Automatischer Verweis ("" = keiner)
    pub auto: String,
    /// Eintrag von Hand ("" = keiner)
    pub hand: String,
    /// Angezeigter Text
    pub angezeigt: String,
    pub stand: Stand,
    /// Bauteil oder Schiene
    pub id: Id,
}

/// Stand aus Hand-Eintrag und Automatik.
fn stand(hand: &str, auto: &str, ohne_auto_fehlt: bool) -> Stand {
    match hand.trim() {
        ecad_core::verweise::AUSBLENDEN => Stand::Aus,
        "" if auto.is_empty() && ohne_auto_fehlt => Stand::Fehlt,
        "" => Stand::Auto,
        h if auto.is_empty() || h == auto => Stand::Hand,
        _ => Stand::Abweichend,
    }
}

fn ort(projekt: &Projekt, blatt_index: usize, p: Punkt) -> String {
    let blatt = &projekt.blaetter[blatt_index];
    projekt
        .format_von(blatt.id)
        .feld_bei(p)
        .map(|f| seitenverweis(blatt_index + 1, f))
        .unwrap_or_else(|| format!("{}.?", blatt_index + 1))
}

/// Welche Art von Verweis steht an diesem Teil?
fn art_von(projekt: &Projekt, geraete: &Geraete, teil: &Bauteil) -> VerweisArt {
    let symbol = projekt.symbole.get(&teil.symbol);
    let art = symbol.map(|s| s.art).unwrap_or_default();
    let mut teile = geraete.teile(&teil.kennzeichen).iter();
    let hat_spule = teile.any(|(_, _, a)| *a == SymbolArt::Spule);
    let verknuepft = !geraete.gegenstuecke(teil.id).is_empty();
    match art {
        SymbolArt::Unterbrechung => VerweisArt::Unterbrechung,
        _ if projekt.ist_einpolig(teil) => VerweisArt::Grundriss,
        a if a.ist_kontakt() && (hat_spule || !verknuepft) => VerweisArt::Kontakt,
        _ => VerweisArt::Stromlaufplan,
    }
}

/// Alle Querverweise des Projekts, Blatt für Blatt.
/// Teile ohne Ziel und ohne Hand-Eintrag (z. B. Taster) fehlen hier,
/// ebenso Schienen-Enden ohne Fortsetzung.
pub fn uebersicht(projekt: &Projekt) -> Vec<Querverweis> {
    let geraete = Geraete::neu(projekt);
    let mut liste = Vec::new();
    for (i, blatt) in projekt.blaetter.iter().enumerate() {
        for teil in &blatt.bauteile {
            let auto = geraete.querverweis_auto(teil.id).unwrap_or_default();
            let hand = teil.verweis.clone().unwrap_or_default();
            let leer = auto.is_empty() && hand.trim().is_empty();
            if leer && !projekt.ist_unterbrechung(teil) {
                continue;
            }
            let art = art_von(projekt, &geraete, teil);
            liste.push(Querverweis {
                art,
                blatt: i + 1,
                ort: ort(projekt, i, teil.lage.position),
                name: teil.kennzeichen.clone(),
                stand: stand(&hand, &auto, art == VerweisArt::Unterbrechung),
                angezeigt: geraete.querverweis(teil.id),
                auto,
                hand,
                id: teil.id,
            });
        }
        for v in schienen_verweise(projekt, blatt.id) {
            let Some(s) = blatt.schienen.iter().find(|s| s.id == v.schiene) else {
                continue;
            };
            let seiten = [
                (
                    VerweisArt::SchieneLinks,
                    &s.verweis_links,
                    v.links_auto,
                    v.links,
                    s.von,
                ),
                (
                    VerweisArt::SchieneRechts,
                    &s.verweis_rechts,
                    v.rechts_auto,
                    v.rechts,
                    s.bis,
                ),
            ];
            for (art, hand, auto, angezeigt, x) in seiten {
                let hand = hand.clone().unwrap_or_default();
                let auto = auto.unwrap_or_default();
                if auto.is_empty() && hand.trim().is_empty() {
                    continue;
                }
                // 1 nm nach innen, damit das Feld sicher im Rahmen liegt
                let innen = if art == VerweisArt::SchieneRechts {
                    -1
                } else {
                    0
                };
                let p = Punkt::neu(ecad_core::Laenge(x.0 + innen), s.y);
                liste.push(Querverweis {
                    art,
                    blatt: i + 1,
                    ort: ort(projekt, i, p),
                    name: s.potenzial.clone(),
                    stand: stand(&hand, &auto, false),
                    auto,
                    hand,
                    angezeigt,
                    id: s.id,
                });
            }
        }
    }
    liste
}

/// Befunde für die Prüfung: (Blatt, Text). Abweichende Hand-Einträge und
/// Unterbrechungspunkte ohne Partner.
pub fn pruefen(projekt: &Projekt) -> Vec<(usize, String)> {
    uebersicht(projekt)
        .into_iter()
        .filter_map(|q| {
            let text = match q.stand {
                Stand::Fehlt => format!(
                    "Unterbrechung {} ({}) hat keinen Partner mit gleichem Namen",
                    q.name, q.ort
                ),
                Stand::Abweichend => format!(
                    "Querverweis {} {} ({}): von Hand \"{}\", automatisch wäre \"{}\" – veraltet?",
                    q.art.name(),
                    q.name,
                    q.ort,
                    q.hand,
                    q.auto
                ),
                _ => return None,
            };
            Some((q.blatt, text))
        })
        .collect()
}

/// Hand-Einträge löschen, damit wieder die Automatik gilt.
/// `alle = false`: nur abweichende Einträge. Gibt die Anzahl zurück.
pub fn zuruecksetzen(projekt: &mut Projekt, alle: bool) -> usize {
    let ziele: Vec<(VerweisArt, Id)> = uebersicht(projekt)
        .into_iter()
        .filter(|q| match q.stand {
            Stand::Abweichend => true,
            Stand::Hand | Stand::Aus => alle,
            _ => false,
        })
        .map(|q| (q.art, q.id))
        .collect();
    for blatt in &mut projekt.blaetter {
        for teil in &mut blatt.bauteile {
            if ziele
                .iter()
                .any(|(a, id)| *id == teil.id && !ist_schiene(*a))
            {
                teil.verweis = None;
            }
        }
        for s in &mut blatt.schienen {
            for (a, id) in &ziele {
                match a {
                    VerweisArt::SchieneLinks if *id == s.id => s.verweis_links = None,
                    VerweisArt::SchieneRechts if *id == s.id => s.verweis_rechts = None,
                    _ => {}
                }
            }
        }
    }
    ziele.len()
}

fn ist_schiene(a: VerweisArt) -> bool {
    matches!(a, VerweisArt::SchieneLinks | VerweisArt::SchieneRechts)
}

/// CSV (Trennzeichen ;) für Excel/LibreOffice.
pub fn als_csv(liste: &[Querverweis]) -> String {
    let zeilen: Vec<Vec<String>> = liste
        .iter()
        .map(|q| {
            vec![
                q.blatt.to_string(),
                q.ort.to_string(),
                q.art.name().to_string(),
                q.name.to_string(),
                q.angezeigt.to_string(),
                q.auto.to_string(),
                q.hand.to_string(),
                q.stand.name().to_string(),
            ]
        })
        .collect();
    ecad_core::stueckliste::csv(
        &[
            "Blatt",
            "Ort",
            "Art",
            "Name",
            "Angezeigt",
            "Automatisch",
            "Von Hand",
            "Stand",
        ],
        &zeilen,
    )
}

#[cfg(test)]
mod tests;
