//! Leitungen im Schaltschrank: Verbindungsnummer, Querschnitt, Aderfarbe.
//!
//! Farben als Kurzzeichen nach IEC 60757 (BK schwarz, BU blau, GNYE grün-gelb …).
//! Vorschlag für die Farben angelehnt an DIN EN 60204-1:
//!
//! | Netz mit Potenzial | Farbe |
//! |---|---|
//! | PE | GNYE (grün-gelb) – nur für den Schutzleiter! |
//! | N | BU (hellblau) |
//! | L1, L2, L3 | BK (schwarz) |
//! | 24V+, 24V- | DBU (dunkelblau, Gleichstrom-Steuerkreis) |
//!
//! Nur ein Vorschlag. Die richtigen Farben legt die Elektrofachkraft fest.

use ecad_core::schnell::SchnellMap;
use ecad_core::verbund::schutzleiter_netze_mit;
use ecad_core::{Id, Leitung, Netz, Netzliste, Projekt, alle_netzlisten};

/// Farben zur Auswahl: (Kurzzeichen, Name).
pub const FARBEN: [(&str, &str); 12] = [
    ("BK", "schwarz"),
    ("BN", "braun"),
    ("GY", "grau"),
    ("BU", "blau (hell)"),
    ("DBU", "dunkelblau"),
    ("RD", "rot"),
    ("OG", "orange"),
    ("WH", "weiß"),
    ("VT", "violett"),
    ("YE", "gelb"),
    ("GN", "grün"),
    ("GNYE", "grün-gelb (PE)"),
];

/// Farbe passend zu den Potenzialen eines Netzes (`None` = kein Vorschlag).
pub fn farbe_vorschlag(potenziale: &[String]) -> Option<&'static str> {
    let hat = |n: &str| potenziale.iter().any(|p| p == n);
    if hat("PE") {
        Some("GNYE")
    } else if hat("N") {
        Some("BU")
    } else if hat("L1") || hat("L2") || hat("L3") {
        Some("BK")
    } else if hat("24V+") || hat("24V-") {
        Some("DBU")
    } else {
        None
    }
}

/// Netze aller Blätter: (Blattnummer ab 1, Netz).
pub(crate) fn alle_netze(netze: &[Netzliste]) -> impl Iterator<Item = (usize, &Netz)> {
    netze
        .iter()
        .enumerate()
        .flat_map(|(i, l)| l.netze.iter().map(move |n| (i + 1, n)))
}

/// Alle Leitungen des Projekts nach Id.
pub(crate) fn leitungen_nach_id(projekt: &Projekt) -> SchnellMap<Id, &Leitung> {
    let alle = projekt.blaetter.iter().flat_map(|b| &b.leitungen);
    alle.map(|l| (l.id, l)).collect()
}

/// Wie `leitungen_nach_id`, zum Ändern.
fn leitungen_mut(projekt: &mut Projekt) -> SchnellMap<Id, &mut Leitung> {
    let alle = projekt.blaetter.iter_mut().flat_map(|b| &mut b.leitungen);
    alle.map(|l| (l.id, l)).collect()
}

/// Verbindungsnummern vergeben. Alle Leitungen eines Netzes bekommen dieselbe Nummer:
/// Netze an einer Schiene den Potenzialnamen ("L1", "24V+"), andere "Blatt.n" ("7.3").
/// `alle` = auch vorhandene Nummern überschreiben. Gibt die Zahl geänderter Leitungen zurück.
pub fn nummerieren(projekt: &mut Projekt, alle: bool) -> usize {
    let mut plan = Vec::new();
    let mut zaehler = SchnellMap::default();
    for (blatt, netz) in alle_netze(&alle_netzlisten(projekt)) {
        if netz.leitungen.is_empty() {
            continue;
        }
        let nummer = match netz.namen().into_iter().next() {
            Some(p) => p,
            None => {
                let z = zaehler.entry(blatt).or_insert(0);
                *z += 1;
                format!("{blatt}.{z}")
            }
        };
        for id in &netz.leitungen {
            plan.push((*id, nummer.clone()));
        }
    }
    let mut geaendert = 0;
    let mut leitungen = leitungen_mut(projekt);
    for (id, nummer) in plan {
        if let Some(l) = leitungen.get_mut(&id)
            && (alle || l.nummer.is_empty())
            && l.nummer != nummer
        {
            l.nummer = nummer;
            geaendert += 1;
        }
    }
    geaendert
}

/// Fehlende Farben nach Potenzial setzen (vorhandene bleiben). Gibt die Anzahl zurück.
pub fn farben_setzen(projekt: &mut Projekt) -> usize {
    let mut plan = Vec::new();
    let netze = alle_netzlisten(projekt);
    let pe = schutzleiter_netze_mit(projekt, &netze);
    for (blatt, netz) in alle_netze(&netze) {
        // Schutzleiter auch hinter einer Klemme
        let farbe = if pe.contains(&(blatt, netz.name.as_str())) {
            Some("GNYE")
        } else {
            farbe_vorschlag(&netz.potenziale)
        };
        if let Some(f) = farbe {
            plan.extend(netz.leitungen.iter().map(|id| (*id, f)));
        }
    }
    let mut geaendert = 0;
    let mut leitungen = leitungen_mut(projekt);
    for (id, f) in plan {
        if let Some(l) = leitungen.get_mut(&id)
            && l.farbe.is_empty()
        {
            l.farbe = f.to_string();
            geaendert += 1;
        }
    }
    geaendert
}

/// Prüfung der Farben: grün-gelb nur für PE, PE nur grün-gelb (sicherheitsrelevant).
/// Gibt (Blattnummer, Text) zurück.
pub fn pruefen(projekt: &Projekt) -> Vec<(usize, String)> {
    pruefen_mit(projekt, &alle_netzlisten(projekt))
}

/// Wie `pruefen`, mit schon berechneten Netzlisten aller Blätter.
pub fn pruefen_mit(projekt: &Projekt, netze: &[Netzliste]) -> Vec<(usize, String)> {
    let mut befunde = Vec::new();
    let pe = schutzleiter_netze_mit(projekt, netze);
    let leitungen = leitungen_nach_id(projekt);
    for (blatt, netz) in alle_netze(netze) {
        let ist_pe = pe.contains(&(blatt, netz.name.as_str()));
        for id in &netz.leitungen {
            let Some(l) = leitungen.get(id) else {
                continue;
            };
            let name = if l.nummer.is_empty() {
                netz.name.clone()
            } else {
                l.nummer.clone()
            };
            if l.farbe == "GNYE" && !ist_pe {
                befunde.push((
                    blatt,
                    format!("Leitung {name}: grün-gelb ist nur für den Schutzleiter erlaubt (sicherheitsrelevant)"),
                ));
            }
            if ist_pe && !l.farbe.is_empty() && l.farbe != "GNYE" {
                befunde.push((
                    blatt,
                    format!("Leitung {name} ist Schutzleiter, Farbe {} statt GNYE (sicherheitsrelevant)", l.farbe),
                ));
            }
        }
    }
    befunde.dedup();
    befunde
}

/// Eine Zeile der Verdrahtungsliste (ein Netz).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verbindung {
    pub blatt: usize,
    pub nummer: String,
    /// Angeschlossene Geräte-Anschlüsse, z. B. ["-F1:2", "-S5:11"]
    pub anschluesse: Vec<String>,
    pub querschnitt: String,
    pub farbe: String,
}

/// Verdrahtungsliste: ein Eintrag je Netz mit Leitungen.
pub fn verdrahtungsliste(projekt: &Projekt) -> Vec<Verbindung> {
    verdrahtungsliste_mit(projekt, &alle_netzlisten(projekt))
}

/// Wie `verdrahtungsliste`, mit schon berechneten Netzlisten aller Blätter.
pub fn verdrahtungsliste_mit(projekt: &Projekt, netze: &[Netzliste]) -> Vec<Verbindung> {
    // Reihenfolge der Leitungen auf dem Blatt (die erste mit Angabe zählt)
    let alle = projekt.blaetter.iter().flat_map(|b| &b.leitungen);
    let nach_id: SchnellMap<Id, (usize, &Leitung)> =
        alle.enumerate().map(|(i, l)| (l.id, (i, l))).collect();
    let mut liste = Vec::new();
    for (blatt, netz) in alle_netze(netze) {
        let mut leitungen: Vec<(usize, &Leitung)> = netz
            .leitungen
            .iter()
            .filter_map(|id| nach_id.get(id).copied())
            .collect();
        leitungen.sort_by_key(|(i, _)| *i);
        if leitungen.is_empty() {
            continue;
        }
        let erstes = |f: fn(&Leitung) -> &String| {
            leitungen
                .iter()
                .map(|(_, l)| f(l))
                .find(|t| !t.is_empty())
                .cloned()
                .unwrap_or_default()
        };
        let mut anschluesse: Vec<String> = netz.namen();
        anschluesse.extend(netz.anschluesse.iter().map(|a| a.to_string()));
        liste.push(Verbindung {
            blatt,
            nummer: erstes(|l| &l.nummer),
            anschluesse,
            querschnitt: erstes(|l| &l.querschnitt),
            farbe: erstes(|l| &l.farbe),
        });
    }
    liste
}

/// Verdrahtungsliste als CSV.
pub fn als_csv(projekt: &Projekt) -> String {
    let zeilen: Vec<Vec<String>> = verdrahtungsliste(projekt)
        .into_iter()
        .map(|v| {
            vec![
                v.blatt.to_string(),
                v.nummer,
                v.anschluesse.join(" / "),
                v.querschnitt,
                v.farbe,
            ]
        })
        .collect();
    ecad_core::stueckliste::csv(
        &["Blatt", "Nummer", "Anschlüsse", "Querschnitt mm²", "Farbe"],
        &zeilen,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn motor() -> Projekt {
        let (mut p, _) = ecad_lib::beispiel::schalter_lampe();
        crate::beispiel_blatt(&mut p).unwrap();
        p
    }

    #[test]
    fn nummern_vergeben() {
        let mut p = motor();
        let n = nummerieren(&mut p, false);
        assert!(n > 10, "{n}");
        assert_eq!(nummerieren(&mut p, false), 0);
        // Leitung an der Schiene 24V+ heißt wie das Potenzial
        let alle: Vec<&ecad_core::Leitung> = p.blaetter.iter().flat_map(|b| &b.leitungen).collect();
        assert!(alle.iter().any(|l| l.nummer == "24V+"));
        assert!(
            alle.iter().any(|l| l.nummer == "5.1"),
            "{:?}",
            alle.iter().map(|l| &l.nummer).collect::<Vec<_>>()
        );
        assert!(alle.iter().all(|l| !l.nummer.is_empty()));
    }

    #[test]
    fn farben_und_pruefung() {
        let mut p = motor();
        assert!(farben_setzen(&mut p) > 0);
        assert_eq!(pruefen(&p), []);
        let alle: Vec<&ecad_core::Leitung> = p.blaetter.iter().flat_map(|b| &b.leitungen).collect();
        assert!(alle.iter().any(|l| l.farbe == "GNYE"));
        assert!(alle.iter().any(|l| l.farbe == "BK"));
        // Schutzleiter falsch eingefärbt → Befund; grün-gelb an Phase → Befund
        for l in p.blaetter.iter_mut().flat_map(|b| &mut b.leitungen) {
            l.farbe = match l.farbe.as_str() {
                "GNYE" => "BK".into(),
                "BK" => "GNYE".into(),
                f => f.into(),
            };
        }
        let b = pruefen(&p);
        assert!(b.iter().any(|(_, t)| t.contains("statt GNYE")), "{b:?}");
        assert!(
            b.iter()
                .any(|(_, t)| t.contains("nur für den Schutzleiter")),
            "{b:?}"
        );
    }

    #[test]
    fn verdrahtungsliste_und_csv() {
        let mut p = motor();
        nummerieren(&mut p, false);
        let liste = verdrahtungsliste(&p);
        assert!(
            liste
                .iter()
                .any(|v| v.anschluesse.contains(&"-M2:PE".to_string())
                    || v.anschluesse.iter().any(|a| a.ends_with(":PE")))
        );
        let csv = als_csv(&p);
        assert!(csv.starts_with("\u{feff}Blatt;Nummer;"), "{csv}");
        assert_eq!(csv.lines().count(), liste.len() + 1);
    }
}
