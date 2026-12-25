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
        for t in blatt
            .bauteile
            .iter()
            .filter(|t| crate::motorschutz::ist_motor(&t.symbol))
        {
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
    for (blatt, t) in crate::motorschutz::pruefen(projekt, netzlisten) {
        v.push(befund(Some(blatt), true, t));
    }
    for t in kontakte_pruefen(projekt) {
        v.push(befund(None, true, t));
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

/// Kontakte im Artikeltext zählen: "1S+1Ö", "2 NO / 1 NC" → (Schließer, Öffner).
/// `None` = steht nichts da.
pub fn kontakte_im_text(text: &str) -> Option<(usize, usize)> {
    let zeichen: Vec<char> = text.to_uppercase().chars().collect();
    let (mut s, mut o, mut gefunden) = (0, 0, false);
    let mut i = 0;
    while i < zeichen.len() {
        let start = i;
        while i < zeichen.len() && zeichen[i].is_ascii_digit() {
            i += 1;
        }
        if i == start {
            i += 1;
            continue;
        }
        // Nicht mitten in einer Nummer wie "LC1D09" oder "0,75"
        let frei = start == 0
            || !(zeichen[start - 1].is_alphanumeric() || ".,-".contains(zeichen[start - 1]));
        let zahl: String = zeichen[start..i].iter().collect();
        let mut j = i;
        while j < zeichen.len() && zeichen[j] == ' ' {
            j += 1;
        }
        let ende = zeichen[j..]
            .iter()
            .position(|c| !c.is_alphabetic())
            .map_or(zeichen.len(), |n| j + n);
        let wort: String = zeichen[j..ende].iter().collect();
        let ziel = match wort.as_str() {
            "S" | "NO" | "SCHLIESSER" => &mut s,
            "Ö" | "OE" | "NC" | "ÖFFNER" => &mut o,
            _ => continue,
        };
        if frei && let Ok(n) = zahl.parse::<usize>() {
            *ziel += n;
            gefunden = true;
        }
        i = ende;
    }
    gefunden.then_some((s, o))
}

/// Mehr Hilfskontakte gezeichnet, als der Artikel hat?
fn kontakte_pruefen(projekt: &Projekt) -> Vec<String> {
    use ecad_core::SymbolArt;
    // Gerät → (Schließer, Öffner, Artikeltexte)
    let mut geraete: BTreeMap<&str, (usize, usize, BTreeSet<&str>)> = BTreeMap::new();
    for t in projekt.blaetter.iter().flat_map(|b| &b.bauteile) {
        let e = geraete.entry(&t.kennzeichen).or_default();
        if let Some(a) = &t.artikel {
            e.2.insert(&a.bezeichnung);
        }
        // Hauptkontakte zählen nicht als Hilfskontakt
        if t.symbol == "hauptkontakte" {
            continue;
        }
        match projekt.symbole.get(&t.symbol).map(|s| s.art) {
            Some(SymbolArt::Schliesser) => e.0 += 1,
            Some(SymbolArt::Oeffner) => e.1 += 1,
            _ => {}
        }
    }
    let mut v = Vec::new();
    for (k, (s, o, artikel)) in geraete {
        // Mehrere Artikel (Schütz + Hilfskontaktblock): Kontakte zusammenzählen
        let da: Vec<(usize, usize)> = artikel.iter().filter_map(|a| kontakte_im_text(a)).collect();
        if da.is_empty() {
            continue;
        }
        let hat = da.iter().fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
        for (name, braucht, hat) in [("Schließer", s, hat.0), ("Öffner", o, hat.1)] {
            if braucht > hat {
                v.push(format!(
                    "{k}: {braucht} {name} gezeichnet, der Artikel hat laut Bezeichnung {hat}"
                ));
            }
        }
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

    #[test]
    fn mehr_kontakte_als_der_artikel_hat() {
        assert_eq!(kontakte_im_text("Schütz 4 kW, 1S+1Ö"), Some((1, 1)));
        assert_eq!(
            kontakte_im_text("Contactor 3P 2NO 1 NC 24VDC"),
            Some((2, 1))
        );
        assert_eq!(kontakte_im_text("LC1D09 24V 9 A"), None);
        assert_eq!(kontakte_im_text("Öffner-Block 2 Öffner"), Some((0, 2)));
        let mut p = beispiel();
        let id = p.bauteil("-Q2").unwrap().id;
        let mut artikel = ecad_core::Artikel {
            bezeichnung: "Schütz 1S".into(),
            ..Default::default()
        };
        p.artikel_setzen(id, Some(artikel.clone())).unwrap();
        assert!(kontakte_pruefen(&p).is_empty());
        artikel.bezeichnung = "Schütz 1NC".into();
        p.artikel_setzen(id, Some(artikel)).unwrap();
        assert_eq!(kontakte_pruefen(&p).len(), 1);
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
