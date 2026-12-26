//! Prüfregeln für den ganzen Plan: Fehler, Warnungen, Hinweise.
//!
//! Nur eine Hilfe! Pläne für Anlagen muss immer eine Elektrofachkraft prüfen.

use std::collections::BTreeMap;

use ecad_core::netze::viele_teile;
use ecad_core::schnell::beide;
use ecad_core::{Geraete, Netzliste, Projekt, SymbolArt, alle_netzlisten};
use serde::Serialize;

/// Wie schlimm ein Befund ist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Stufe {
    /// Plan ist falsch oder gefährlich (z. B. Kurzschluss).
    Fehler,
    /// Wahrscheinlich ein Versehen (z. B. offener Pin).
    Warnung,
    /// Nur zur Info (z. B. Lizenz importierter Symbole).
    Hinweis,
}

/// Ein Ergebnis der Prüfung.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Befund {
    pub stufe: Stufe,
    /// Blattnummer ab 1, `None` = ganzes Projekt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blatt: Option<usize>,
    pub text: String,
}

impl Befund {
    fn neu(stufe: Stufe, blatt: Option<usize>, text: impl Into<String>) -> Befund {
        Befund {
            stufe,
            blatt,
            text: text.into(),
        }
    }
}

/// Alle Regeln ausführen. Sortiert: Fehler zuerst.
pub fn pruefen(projekt: &Projekt) -> Vec<Befund> {
    // Netze nur einmal berechnen, alle Regeln benutzen sie
    let netze = &alle_netzlisten(projekt);
    // Große Pläne: vier Gruppen gleichzeitig auf mehreren Kernen
    let gross = viele_teile(projekt);
    let ((a, b), (c, d)) = beide(
        gross,
        || {
            beide(
                gross,
                || projekt_regeln(projekt),
                || netz_regeln(projekt, netze),
            )
        },
        || {
            beide(
                gross,
                || leitungs_regeln(projekt, netze),
                || schrank_regeln(projekt, netze),
            )
        },
    );
    let mut befunde = [a, b, c, d].concat();
    befunde.sort_by_key(|b| (b.stufe, b.blatt));
    befunde
}

/// Widersprüche im Projekt und unsichtbare Leitungen.
fn projekt_regeln(projekt: &Projekt) -> Vec<Befund> {
    let mut befunde: Vec<Befund> = projekt
        .pruefen()
        .into_iter()
        .map(|f| Befund::neu(Stufe::Fehler, None, f.to_string()))
        .collect();

    // Alte Pläne: beim Verschieben auf Länge 0 geschrumpfte Leitungen
    for (i, b) in projekt.blaetter.iter().enumerate() {
        for l in &b.leitungen {
            let p = l.punkte[0];
            if l.punkte.iter().all(|q| *q == p) {
                let text = format!(
                    "Unsichtbare Leitung (Länge 0) bei X {} mm, Y {} mm",
                    p.x.als_mm(),
                    p.y.als_mm()
                );
                befunde.push(Befund::neu(
                    Stufe::Hinweis,
                    Some(i + 1),
                    text.replace('.', ","),
                ));
            }
        }
    }
    befunde
}

/// Kurzschluss, offene Anschlüsse, Spulen und Kontakte.
fn netz_regeln(projekt: &Projekt, netze: &[Netzliste]) -> Vec<Befund> {
    let mut befunde = Vec::new();
    let geraete = Geraete::neu(projekt);
    // Sicherheitsrelevant: zwei Potenziale verbunden, auch über Klemmen und Blätter
    let verbund = ecad_core::verbund::pruefen_mit(projekt, netze);
    for k in verbund {
        let stufe = if k.kurzschluss {
            Stufe::Fehler
        } else {
            Stufe::Warnung
        };
        befunde.push(Befund::neu(stufe, k.blatt, k.text));
    }

    for (i, (blatt, liste)) in projekt.blaetter.iter().zip(netze).enumerate() {
        let nr = Some(i + 1);
        // Offene Anschlüsse je Gerät zusammenfassen (kürzere Liste)
        let mut offen: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for a in &liste.offene_pins {
            offen.entry(&a.kennzeichen).or_default().push(&a.pin);
        }
        for (geraet, pins) in offen {
            let text = match pins.as_slice() {
                [pin] => format!("Anschluss {geraet}:{pin} ist nicht verbunden"),
                _ => format!(
                    "{geraet}: {} Anschlüsse nicht verbunden ({})",
                    pins.len(),
                    pins.join(", ")
                ),
            };
            befunde.push(Befund::neu(Stufe::Warnung, nr, text));
        }
        for teil in &blatt.bauteile {
            let art = art_von(projekt, &teil.symbol);
            // Nur Relais/Schütze (-K…) brauchen eine Spule; Taster (-S…) nicht
            let braucht_spule = teil.kennzeichen.starts_with("-K");
            if art.ist_kontakt() && braucht_spule && !hat_spule(&geraete, &teil.kennzeichen) {
                befunde.push(Befund::neu(
                    Stufe::Warnung,
                    nr,
                    format!("Kontakt {} hat keine Spule im Plan", teil.kennzeichen),
                ));
            }
            if art == SymbolArt::Spule && !hat_kontakte(&geraete, &teil.kennzeichen) {
                befunde.push(Befund::neu(
                    Stufe::Hinweis,
                    nr,
                    format!("Spule {} hat noch keine Kontakte", teil.kennzeichen),
                ));
            }
        }
    }
    befunde
}

/// Lizenzen, Haus, Kennzeichen, Leitungsfarben, Querverweise, Schrank-Aufbau.
fn leitungs_regeln(projekt: &Projekt, netze: &[Netzliste]) -> Vec<Befund> {
    let mut befunde = Vec::new();
    // Lizenzen importierter Symbole, die wirklich benutzt werden
    let mut lizenzen: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for blatt in &projekt.blaetter {
        for teil in &blatt.bauteile {
            if let Some(q) = projekt
                .symbole
                .get(&teil.symbol)
                .and_then(|s| s.quelle.as_ref())
            {
                let liste = lizenzen.entry(q.lizenz.as_str()).or_default();
                if !liste.contains(&teil.symbol.as_str()) {
                    liste.push(teil.symbol.as_str());
                }
            }
        }
    }
    for (lizenz, symbole) in lizenzen {
        befunde.push(Befund::neu(
            Stufe::Hinweis,
            None,
            format!(
                "Fremde Symbole mit Lizenz {lizenz}: {} (bei Weitergabe Quelle nennen)",
                symbole.join(", ")
            ),
        ));
    }

    // Regeln der Hausinstallation (RCD, Schutz/Querschnitt, DIN 18015-2)
    use modul_haus::pruefregeln::{self, Schwere};
    for h in pruefregeln::pruefen_mit(projekt, netze) {
        let stufe = match h.schwere {
            Schwere::Fehler => Stufe::Fehler,
            Schwere::Warnung => Stufe::Warnung,
            Schwere::Hinweis => Stufe::Hinweis,
        };
        befunde.push(Befund::neu(stufe, h.blatt, h.text));
    }

    // Kennzeichen nach IEC 81346 (Schreibweise, Kennbuchstabe)
    for b in modul_schrank::bmk::pruefen(projekt) {
        let stufe = if b.warnung {
            Stufe::Warnung
        } else {
            Stufe::Hinweis
        };
        befunde.push(Befund::neu(stufe, Some(b.blatt), b.text));
    }

    // Leitungsfarben: grün-gelb nur für PE (sicherheitsrelevant)
    for (blatt, text) in modul_schrank::leitungen::pruefen_mit(projekt, netze) {
        befunde.push(Befund::neu(Stufe::Warnung, Some(blatt), text));
    }

    // Querverweise: Unterbrechung ohne Partner (Warnung), Hand-Eintrag weicht ab (Hinweis)
    for (blatt, text) in modul_schrank::querverweise::pruefen(projekt) {
        let stufe = if text.starts_with("Unterbrechung") {
            Stufe::Warnung
        } else {
            Stufe::Hinweis
        };
        befunde.push(Befund::neu(stufe, Some(blatt), text));
    }

    // Schrank-Aufbau: Überlappung, Kanal, Rand (Warnung), Reserve/fehlend (Hinweis)
    for (warnung, text) in modul_schrank::aufbau::pruefen(projekt) {
        let stufe = if warnung {
            Stufe::Warnung
        } else {
            Stufe::Hinweis
        };
        befunde.push(Befund::neu(stufe, None, text));
    }
    befunde
}

/// Klemmen, Motor-PE, Verbindungsnummern, Artikel und Kabel.
fn schrank_regeln(projekt: &Projekt, netze: &[Netzliste]) -> Vec<Befund> {
    let mut befunde = Vec::new();
    // Schaltschrank: Klemmen, Motor-PE, doppelte Verbindungsnummern, Artikel
    for r in modul_schrank::regeln::pruefen_mit(projekt, netze) {
        let stufe = if r.warnung {
            Stufe::Warnung
        } else {
            Stufe::Hinweis
        };
        befunde.push(Befund::neu(stufe, r.blatt, r.text));
    }

    // Kabel: Aderzahl, Schutzleiter, Verbindungen
    for (warnung, text) in modul_schrank::kabel::pruefen_mit(projekt, netze) {
        let stufe = if warnung {
            Stufe::Warnung
        } else {
            Stufe::Hinweis
        };
        befunde.push(Befund::neu(stufe, None, text));
    }
    befunde
}

fn art_von(projekt: &Projekt, symbol: &str) -> SymbolArt {
    projekt
        .symbole
        .get(symbol)
        .map(|s| s.art)
        .unwrap_or_default()
}

fn hat_kontakte(geraete: &Geraete, kennzeichen: &str) -> bool {
    let mut teile = geraete.teile(kennzeichen).iter();
    teile.any(|(_, _, art)| art.ist_kontakt())
}

fn hat_spule(geraete: &Geraete, kennzeichen: &str) -> bool {
    let mut teile = geraete.teile(kennzeichen).iter();
    teile.any(|(_, _, art)| *art == SymbolArt::Spule)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecad_core::{Laenge, Lage, Punkt};

    #[test]
    fn findet_kurzschluss() {
        let (mut p, b) = ecad_lib::beispiel::schalter_lampe();
        // Leitung direkt von L1 nach N: verboten!
        let y = |name: &str| {
            let s = &p.blatt(b).unwrap().schienen;
            s.iter().find(|s| s.potenzial == name).unwrap().y
        };
        let (l1, n) = (y("L1"), y("N"));
        let x = Laenge::mm(200);
        p.leitung_ziehen(b, &[Punkt::neu(x, l1), Punkt::neu(x, n)])
            .unwrap();
        let befunde = pruefen(&p);
        assert_eq!(befunde[0].stufe, Stufe::Fehler);
        assert_eq!(befunde[0].blatt, Some(1));
        assert!(befunde[0].text.contains("KURZSCHLUSS"), "{befunde:?}");
        assert!(befunde[0].text.contains("L1 und N"), "{befunde:?}");
    }

    #[test]
    fn haus_regeln_laufen_mit() {
        let (mut p, _) = ecad_lib::beispiel::schalter_lampe();
        modul_haus::beispiel_blatt(&mut p).unwrap();
        let mut k = p.stromkreis("F1").unwrap().clone();
        k.rcd.clear();
        p.stromkreis_aendern("F1", k).unwrap();
        let befunde = pruefen(&p);
        assert_eq!(befunde[0].stufe, Stufe::Fehler);
        assert!(befunde[0].text.contains("ohne RCD"), "{befunde:?}");
    }

    #[test]
    fn bmk_regeln_laufen_mit() {
        let (mut p, b) = ecad_lib::beispiel::schalter_lampe();
        p.bauteil_setzen(b, "schliesser", "K7", Lage::bei(Punkt::mm(300, 100)))
            .unwrap();
        let befunde = pruefen(&p);
        assert!(
            befunde
                .iter()
                .any(|b| b.stufe == Stufe::Warnung && b.text.contains("\"K7\": muss mit")),
            "{befunde:?}"
        );
    }

    #[test]
    fn beispiel_ist_sauber() {
        let (p, _) = ecad_lib::beispiel::schalter_lampe();
        assert_eq!(pruefen(&p), []);
    }

    #[test]
    fn findet_offenen_pin_und_kontakt_ohne_spule() {
        let (mut p, b) = ecad_lib::beispiel::schalter_lampe();
        let lage = Lage::bei(Punkt::mm(200, 120));
        p.bauteil_setzen(b, "schliesser", "-K9", lage).unwrap();
        let befunde = pruefen(&p);
        let texte: Vec<&str> = befunde.iter().map(|b| b.text.as_str()).collect();
        assert!(
            texte.contains(&"Kontakt -K9 hat keine Spule im Plan"),
            "{texte:?}"
        );
        // Beide Pins offen: eine Zeile für das Gerät
        assert!(
            texte.contains(&"-K9: 2 Anschlüsse nicht verbunden (13, 14)"),
            "{texte:?}"
        );
        assert!(befunde.iter().all(|b| b.stufe != Stufe::Fehler));
    }
}
