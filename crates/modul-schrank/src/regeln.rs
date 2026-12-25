//! Prüfregeln für den Schaltschrank (zusätzlich zu den Regeln der einzelnen Teile).
//!
//! - Klemmen: offen oder Lücke in der Nummerierung (aus dem Klemmenplan)
//! - Motor ohne Schutzleiter (sicherheitsrelevant)
//! - Gleiche Verbindungsnummer an verschiedenen Netzen
//! - Schrank-Geräte ohne Artikel (fehlen in der Bestellung)
//!
//! Nur eine Hilfe! Die Elektrofachkraft prüft den Plan.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use ecad_core::verbund::schutzleiter_netze_mit;
use ecad_core::{Netzliste, Projekt, alle_netzlisten};

/// Ein Befund: Blatt (falls bekannt), Warnung oder Hinweis, Text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Regelbefund {
    pub blatt: Option<usize>,
    pub warnung: bool,
    pub text: String,
}

fn befund(blatt: Option<usize>, warnung: bool, text: String) -> Regelbefund {
    Regelbefund {
        blatt,
        warnung,
        text,
    }
}

/// Alle Schrank-Regeln.
pub fn pruefen(projekt: &Projekt) -> Vec<Regelbefund> {
    pruefen_mit(projekt, &alle_netzlisten(projekt))
}

/// Wie `pruefen`, mit schon berechneten Netzlisten aller Blätter.
pub fn pruefen_mit(projekt: &Projekt, netzlisten: &[Netzliste]) -> Vec<Regelbefund> {
    let mut v = Vec::new();
    // Klemmen: offen / Lücke (Hinweis)
    for leiste in crate::klemmen::klemmenplan_mit(projekt, netzlisten) {
        for h in leiste.hinweise {
            v.push(befund(None, false, h));
        }
    }
    // Motor ohne Schutzleiter: Pin "PE" nicht am Potenzial PE (auch über Klemmen)
    let pe = schutzleiter_netze_mit(projekt, netzlisten);
    for (i, (blatt, liste)) in projekt.blaetter.iter().zip(netzlisten).enumerate() {
        for t in blatt.bauteile.iter().filter(|t| t.symbol == "motor") {
            let mit_pe = liste.netze.iter().any(|n| {
                n.anschluesse
                    .iter()
                    .any(|a| a.kennzeichen == t.kennzeichen && a.pin == "PE")
                    && pe.contains(&(i + 1, n.name.as_str()))
            });
            if !mit_pe {
                v.push(befund(
                    Some(i + 1),
                    true,
                    format!(
                        "Motor {}: PE ist nicht am Schutzleiter angeschlossen (sicherheitsrelevant)",
                        t.kennzeichen
                    ),
                ));
            }
        }
    }
    // Verbindungsnummer an mehreren Netzen. Netze mit Potenzial (L1, 24V+ …)
    // gehören über Blätter zusammen, andere sind je Blatt eigene Netze.
    let mut nummern: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    let mut blatt_von: BTreeMap<&str, usize> = BTreeMap::new();
    let leitungen = crate::leitungen::leitungen_nach_id(projekt);
    for (b, n) in crate::leitungen::alle_netze(netzlisten) {
        let nummeriert = n.leitungen.iter().filter_map(|id| leitungen.get(id));
        let mut nummeriert = nummeriert.filter(|l| !l.nummer.is_empty()).peekable();
        if nummeriert.peek().is_none() {
            continue;
        }
        let namen = n.namen();
        let wer = if namen.is_empty() {
            format!("{b}/{}", n.name)
        } else {
            namen.join("+")
        };
        for l in nummeriert {
            nummern.entry(&l.nummer).or_default().insert(wer.clone());
            blatt_von.entry(&l.nummer).or_insert(b);
        }
    }
    for (nr, netze) in nummern {
        if netze.len() > 1 {
            v.push(befund(
                blatt_von.get(nr).copied(),
                true,
                format!(
                    "Verbindungsnummer {nr} steht an {} verschiedenen Netzen",
                    netze.len()
                ),
            ));
        }
    }
    // Schrank-Geräte ohne Artikel. Erst melden, wenn schon Artikel gewählt
    // werden (sonst stört der Hinweis beim ersten Zeichnen).
    let geraete: BTreeSet<String> = crate::aufbau::geraete(projekt)
        .into_iter()
        .map(|g| g.kennzeichen.split(':').next().unwrap_or("").to_string())
        .collect();
    let mit_artikel: HashSet<&str> = projekt
        .blaetter
        .iter()
        .flat_map(|b| &b.bauteile)
        .filter(|t| t.artikel.is_some())
        .filter_map(|t| t.kennzeichen.split(':').next())
        .collect();
    let ohne: Vec<String> = geraete
        .iter()
        .filter(|k| !mit_artikel.contains(k.as_str()))
        .cloned()
        .collect();
    if !ohne.is_empty() && ohne.len() < geraete.len() {
        v.push(befund(
            None,
            false,
            format!(
                "{} Schrank-Geräte ohne Artikel (fehlen in der Bestellung): {}",
                ohne.len(),
                ohne.join(", ")
            ),
        ));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecad_core::{Lage, Punkt};

    fn beispiel() -> Projekt {
        let (mut p, _) = ecad_lib::beispiel::schalter_lampe();
        crate::beispiel_blatt(&mut p).unwrap();
        p
    }

    #[test]
    fn beispiel_sauber_artikel_erst_wenn_begonnen() {
        let mut p = beispiel();
        assert!(pruefen(&p).is_empty(), "{:?}", pruefen(&p));
        // Ein Gerät bekommt einen Artikel: jetzt fehlen die anderen
        let id = p.bauteil("-K1").unwrap().id;
        let artikel = ecad_core::Artikel {
            bezeichnung: "Schütz".into(),
            ..Default::default()
        };
        p.artikel_setzen(id, Some(artikel)).unwrap();
        let b = pruefen(&p);
        assert!(
            b.iter()
                .any(|b| !b.warnung && b.text.contains("ohne Artikel")),
            "{b:?}"
        );
        assert!(b.iter().all(|b| !b.text.contains("-K1,")), "{b:?}");
    }

    /// PE-Schiene, Klemme, grün-gelbe Leitung, Motor: alles richtig.
    #[test]
    fn motor_pe_ueber_klemme_ist_in_ordnung() {
        use ecad_core::Laenge;
        let mut p = Projekt::neu("Test");
        for s in ecad_lib::grundsymbole() {
            p.symbol_hinzufuegen(s).unwrap();
        }
        let b = p.blatt_anlegen("Motor");
        p.schiene_setzen(b, "PE", Laenge::mm(20)).unwrap();
        p.bauteil_setzen(b, "motor", "-M1", Lage::bei(Punkt::mm(100, 100)))
            .unwrap();
        p.bauteil_setzen(b, "klemme", "-X1:1", Lage::bei(Punkt::mm(150, 60)))
            .unwrap();
        p.leitung_ziehen(b, &[Punkt::mm(150, 20), Punkt::mm(150, 55)])
            .unwrap();
        let motor = [Punkt::mm(150, 65), Punkt::mm(150, 110), Punkt::mm(100, 110)];
        let l = p.leitung_ziehen(b, &motor).unwrap();
        let pe_fehlt = |p: &Projekt| pruefen(p).iter().any(|b| b.text.contains("PE ist nicht"));
        assert!(!pe_fehlt(&p), "{:?}", pruefen(&p));
        // Farbe: Vorschlag GNYE, kein Fehlalarm; andere Farbe wird gemeldet
        crate::leitungen::farben_setzen(&mut p);
        assert_eq!(p.leitung_mut(l).unwrap().farbe, "GNYE");
        assert!(crate::leitungen::pruefen(&p).is_empty());
        p.leitung_mut(l).unwrap().farbe = "BK".into();
        assert_eq!(crate::leitungen::pruefen(&p).len(), 1);
        // Kabel von der Klemmenleiste zum Motor: PE liegt auf der grün-gelben Ader
        let kabel = ecad_core::Kabel {
            kennzeichen: "-W1".into(),
            typ: "4G1,5".into(),
            von: "-X1".into(),
            nach: "-M1".into(),
            ..Default::default()
        };
        let adern = crate::kabel::adern(&p, &kabel).adern;
        let gnye = adern.iter().find(|a| a.kennung == "GNYE").unwrap();
        assert_eq!((gnye.von.as_str(), gnye.nach.as_str()), ("-X1:1", "-M1:PE"));
        // Leitung weg: jetzt fehlt PE wirklich
        p.leitung_loeschen(l).unwrap();
        assert!(pe_fehlt(&p));
    }

    #[test]
    fn motor_ohne_pe_und_doppelte_nummer() {
        let mut p = beispiel();
        let blatt = p.blaetter[0].id;
        p.bauteil_setzen(blatt, "motor", "-M9", Lage::bei(Punkt::mm(300, 150)))
            .unwrap();
        // Zwei getrennte Leitungen mit gleicher Nummer
        let a = p
            .leitung_ziehen(blatt, &[Punkt::mm(350, 100), Punkt::mm(360, 100)])
            .unwrap();
        let b = p
            .leitung_ziehen(blatt, &[Punkt::mm(350, 120), Punkt::mm(360, 120)])
            .unwrap();
        for id in [a, b] {
            p.leitung_mut(id).unwrap().nummer = "99".into();
        }
        let befunde = pruefen(&p);
        assert!(
            befunde.iter().any(|b| b.warnung && b.text.contains("-M9")),
            "{befunde:?}"
        );
        assert!(
            befunde
                .iter()
                .any(|b| b.warnung && b.text.contains("Verbindungsnummer 99")),
            "{befunde:?}"
        );
    }
}
