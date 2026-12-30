//! Verteilerplan: Übersicht aller Stromkreise mit ihren Verbrauchern.

use ecad_core::{Projekt, Stromkreis};

/// Was für ein Installations-Teil ist das?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Teilart {
    Steckdose(usize),
    Leuchte,
    Schalter,
    Geraet,
    /// Klingel (Klingeltrafo) und Rauchmelder (Batterie): brauchen keinen Stromkreis
    Melder,
    /// Abzweigdose, Verteiler: zählen nicht als Verbraucher
    Verteilung,
}

/// Art eines Installations-Symbols. `None` = kein Haus-Symbol.
pub fn teilart(symbol: &str) -> Option<Teilart> {
    Some(match symbol {
        "steckdose" => Teilart::Steckdose(1),
        "steckdose_2fach" => Teilart::Steckdose(2),
        "leuchte" => Teilart::Leuchte,
        "ausschalter" | "serienschalter" | "wechselschalter" | "kreuzschalter" | "taster_haus" => {
            Teilart::Schalter
        }
        // Schaltet das Licht, nur ohne Hand
        "bewegungsmelder" => Teilart::Schalter,
        "herd" | "durchlauferhitzer" => Teilart::Geraet,
        "klingel" | "rauchmelder" => Teilart::Melder,
        "abzweigdose" | "verteiler" => Teilart::Verteilung,
        _ => return None,
    })
}

/// Eine Zeile im Verteilerplan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KreisZeile {
    pub kreis: Stromkreis,
    /// Steckdosen-Plätze (2-fach zählt 2)
    pub steckdosen: usize,
    pub leuchten: usize,
    pub schalter: usize,
    /// Großgeräte, z. B. "-E3 (herd)"
    pub geraete: Vec<String>,
    /// Alle Kennzeichen im Kreis
    pub bauteile: Vec<String>,
}

/// Verteilerplan berechnen. Zweiter Wert: Haus-Teile ohne Stromkreis.
pub fn verteilerplan(projekt: &Projekt) -> (Vec<KreisZeile>, Vec<String>) {
    let mut zeilen: Vec<KreisZeile> = projekt
        .stromkreise
        .iter()
        .map(|k| KreisZeile {
            kreis: k.clone(),
            steckdosen: 0,
            leuchten: 0,
            schalter: 0,
            geraete: Vec::new(),
            bauteile: Vec::new(),
        })
        .collect();
    let mut ohne = Vec::new();
    for teil in projekt.blaetter.iter().flat_map(|b| &b.bauteile) {
        let Some(art) = teilart(&teil.symbol) else {
            continue;
        };
        let zeile = teil
            .stromkreis
            .as_ref()
            .and_then(|k| zeilen.iter_mut().find(|z| &z.kreis.name == k));
        let Some(z) = zeile else {
            if !matches!(art, Teilart::Verteilung | Teilart::Melder) {
                ohne.push(teil.kennzeichen.clone());
            }
            continue;
        };
        match art {
            Teilart::Steckdose(n) => z.steckdosen += n,
            Teilart::Leuchte => z.leuchten += 1,
            Teilart::Schalter => z.schalter += 1,
            Teilart::Geraet => z
                .geraete
                .push(format!("{} ({})", teil.kennzeichen, teil.symbol)),
            Teilart::Melder | Teilart::Verteilung => {}
        }
        z.bauteile.push(teil.kennzeichen.clone());
    }
    (zeilen, ohne)
}

/// Verteilerplan als Text-Tabelle.
pub fn als_text(projekt: &Projekt) -> String {
    let (zeilen, ohne) = verteilerplan(projekt);
    if zeilen.is_empty() {
        return "Noch keine Stromkreise angelegt.\n".into();
    }
    let mut t = String::from(
        "Kreis  Schutz  RCD         Leitung        Raum          Steckd. Leucht. Schalt. Geräte / Bezeichnung\n",
    );
    for z in &zeilen {
        let k = &z.kreis;
        let leer = |s: &str| {
            if s.is_empty() {
                "-".to_string()
            } else {
                s.to_string()
            }
        };
        let mut rest = z.geraete.join(", ");
        if !k.bezeichnung.is_empty() {
            if !rest.is_empty() {
                rest.push_str(" · ");
            }
            rest.push_str(&k.bezeichnung);
        }
        t.push_str(&format!(
            "{:<6} {:<7} {:<11} {:<14} {:<13} {:>7} {:>7} {:>7} {}\n",
            k.name,
            leer(&k.schutz),
            leer(&k.rcd),
            leer(&k.leitung),
            leer(&k.raum),
            z.steckdosen,
            z.leuchten,
            z.schalter,
            rest
        ));
    }
    if !ohne.is_empty() {
        t.push_str(&format!("Ohne Stromkreis: {}\n", ohne.join(", ")));
    }
    t
}

/// Verteilerplan als CSV.
pub fn als_csv(projekt: &Projekt) -> String {
    let (zeilen, _) = verteilerplan(projekt);
    let zeilen: Vec<Vec<String>> = zeilen
        .into_iter()
        .map(|z| {
            let k = z.kreis;
            vec![
                k.name,
                k.bezeichnung,
                k.schutz,
                k.rcd,
                k.leitung,
                k.raum,
                z.steckdosen.to_string(),
                z.leuchten.to_string(),
                z.schalter.to_string(),
                z.geraete.join(", "),
                z.bauteile.join(", "),
            ]
        })
        .collect();
    ecad_core::stueckliste::csv(
        &[
            "Kreis",
            "Bezeichnung",
            "Schutz",
            "RCD",
            "Leitung",
            "Raum",
            "Steckdosen",
            "Leuchten",
            "Schalter",
            "Geräte",
            "Teile",
        ],
        &zeilen,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beispiel_verteilerplan() {
        let (mut p, _) = ecad_lib::beispiel::schalter_lampe();
        crate::beispiel_blatt(&mut p).unwrap();
        let (zeilen, ohne) = verteilerplan(&p);
        assert!(ohne.is_empty(), "{ohne:?}");
        assert_eq!(zeilen.len(), 3);
        let f1 = &zeilen[0];
        assert_eq!((f1.steckdosen, f1.leuchten, f1.schalter), (1, 1, 1));
        assert_eq!(zeilen[1].steckdosen, 2);
        assert_eq!(zeilen[2].geraete, ["-E3 (herd)"]);
        let text = als_text(&p);
        assert!(text.contains("F3     B16"), "{text}");
    }

    #[test]
    fn teile_ohne_kreis_werden_gemeldet() {
        let (mut p, _) = ecad_lib::beispiel::schalter_lampe();
        crate::beispiel_blatt(&mut p).unwrap();
        p.stromkreis_loeschen("F2").unwrap();
        let (_, ohne) = verteilerplan(&p);
        assert_eq!(ohne, ["-X4"]);
        assert!(als_text(&p).contains("Ohne Stromkreis: -X4"));
    }
}
