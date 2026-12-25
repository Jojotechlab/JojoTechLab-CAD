//! Räume im Grundriss: Fläche und welche Installations-Teile darin liegen.

use ecad_core::grundriss::zahl;
use ecad_core::{Projekt, Raum};

use crate::verteiler::{Teilart, teilart};

/// Ein Raum mit seinem Inhalt.
#[derive(Debug, Clone, PartialEq)]
pub struct RaumInhalt {
    /// Blattnummer ab 1
    pub blatt: usize,
    pub raum: Raum,
    /// Fläche in m² (mit Maßstab des Blatts)
    pub flaeche: f64,
    /// Steckdosen-Plätze (2-fach = 2)
    pub steckdosen: usize,
    pub leuchten: usize,
    pub schalter: usize,
    /// Kennzeichen aller Haus-Teile im Raum
    pub bauteile: Vec<String>,
}

/// Alle Räume aller Blätter mit Inhalt.
pub fn raeume(projekt: &Projekt) -> Vec<RaumInhalt> {
    let mut liste = Vec::new();
    for (i, blatt) in projekt.blaetter.iter().enumerate() {
        let massstab = blatt.massstab.unwrap_or(1);
        for raum in &blatt.raeume {
            let mut r = RaumInhalt {
                blatt: i + 1,
                raum: raum.clone(),
                flaeche: raum.flaeche_m2(massstab),
                steckdosen: 0,
                leuchten: 0,
                schalter: 0,
                bauteile: Vec::new(),
            };
            for teil in &blatt.bauteile {
                let Some(art) = teilart(&teil.symbol) else {
                    continue;
                };
                // Teil gehört zum kleinsten Raum, in dem es liegt
                let zuhause = projekt.raum_bei(blatt.id, teil.lage.position);
                if zuhause.map(|z| z.id) != Some(raum.id) {
                    continue;
                }
                match art {
                    Teilart::Steckdose(n) => r.steckdosen += n,
                    Teilart::Leuchte => r.leuchten += 1,
                    Teilart::Schalter => r.schalter += 1,
                    _ => {}
                }
                r.bauteile.push(teil.kennzeichen.clone());
            }
            liste.push(r);
        }
    }
    liste
}

/// Räume als Text-Tabelle.
pub fn als_text(projekt: &Projekt) -> String {
    let liste = raeume(projekt);
    if liste.is_empty() {
        return "Noch keine Räume gezeichnet.\n".into();
    }
    let mut t = String::from("Blatt  Raum              Fläche    Steckd. Leucht. Schalt. Teile\n");
    for r in &liste {
        t.push_str(&format!(
            "{:<6} {:<17} {:>6} m² {:>7} {:>7} {:>7} {}\n",
            r.blatt,
            r.raum.name,
            zahl(r.flaeche, 1),
            r.steckdosen,
            r.leuchten,
            r.schalter,
            r.bauteile.join(", ")
        ));
    }
    t
}

/// Räume als CSV (Fläche mit Komma, z. B. "24,9").
pub fn als_csv(projekt: &Projekt) -> String {
    let zeilen: Vec<Vec<String>> = raeume(projekt)
        .into_iter()
        .map(|r| {
            vec![
                r.blatt.to_string(),
                r.raum.name,
                zahl(r.flaeche, 2),
                r.steckdosen.to_string(),
                r.leuchten.to_string(),
                r.schalter.to_string(),
                r.bauteile.join(", "),
            ]
        })
        .collect();
    ecad_core::stueckliste::csv(
        &[
            "Blatt",
            "Raum",
            "Fläche m²",
            "Steckdosen",
            "Leuchten",
            "Schalter",
            "Teile",
        ],
        &zeilen,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beispiel_raeume() {
        let (mut p, _) = ecad_lib::beispiel::schalter_lampe();
        crate::beispiel_blatt(&mut p).unwrap();
        let liste = raeume(&p);
        assert_eq!(liste.len(), 2);
        let wohn = &liste[0];
        assert_eq!(wohn.raum.name, "Wohnzimmer");
        assert_eq!(zahl(wohn.flaeche, 1), "24,9");
        assert_eq!((wohn.steckdosen, wohn.leuchten, wohn.schalter), (3, 1, 1));
        assert_eq!(liste[1].bauteile, ["-E3"]);
        assert!(als_text(&p).contains("Küche"));
    }

    #[test]
    fn raeume_als_csv() {
        let (mut p, _) = ecad_lib::beispiel::schalter_lampe();
        crate::beispiel_blatt(&mut p).unwrap();
        let t = als_csv(&p);
        assert!(t.contains("\r\n4;Wohnzimmer;24,94;3;1;1;"), "{t}");
    }
}
