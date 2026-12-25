//! Etiketten für den Schrank: Geräte, Klemmen, Kabel, Adern. Als PDF-Bogen und CSV.

use std::collections::BTreeSet;

use ecad_core::Projekt;
use ecad_core::blattbild::{Blattbild, Element, Senkrecht, TINTE, Waagerecht};

/// Wofür sind die Etiketten?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Art {
    Geraete,
    Klemmen,
    Kabel,
    Leitungen,
}

impl Art {
    pub const ALLE: [Art; 4] = [Art::Geraete, Art::Klemmen, Art::Kabel, Art::Leitungen];

    pub fn name(self) -> &'static str {
        match self {
            Art::Geraete => "Geräte",
            Art::Klemmen => "Klemmen",
            Art::Kabel => "Kabel (beide Enden)",
            Art::Leitungen => "Verbindungsnummern (beide Enden)",
        }
    }

    /// Übliche Größe in mm (Breite, Höhe).
    pub fn groesse(self) -> (f64, f64) {
        match self {
            Art::Geraete => (27.0, 12.5),
            Art::Klemmen => (5.0, 5.0),
            Art::Kabel => (40.0, 10.0),
            Art::Leitungen => (12.0, 4.0),
        }
    }
}

/// Texte in sinnvoller Reihenfolge.
pub fn texte(projekt: &Projekt, art: Art) -> Vec<String> {
    let teile = projekt.blaetter.iter().flat_map(|b| &b.bauteile);
    match art {
        Art::Geraete => {
            let ohne = |s: &str| {
                projekt
                    .symbole
                    .get(s)
                    .is_some_and(|s| s.kennbuchstabe.is_empty())
            };
            let mut gesehen = BTreeSet::new();
            teile
                .filter(|t| !t.kennzeichen.contains(':') && !ohne(&t.symbol))
                .filter(|t| gesehen.insert(t.kennzeichen.clone()))
                .map(|t| t.kennzeichen.clone())
                .collect()
        }
        Art::Klemmen => crate::klemmen::klemmenplan(projekt)
            .into_iter()
            .flat_map(|l| {
                let nummern = l.klemmen.into_iter().map(|k| k.nummer);
                std::iter::once(l.name).chain(nummern).collect::<Vec<_>>()
            })
            .collect(),
        Art::Kabel => projekt
            .kabel
            .iter()
            .flat_map(|k| {
                let ende = |ziel: &str| format!("{}\n{ziel}", k.kennzeichen);
                [ende(&k.nach), ende(&k.von)]
            })
            .collect(),
        Art::Leitungen => {
            let l = projekt.blaetter.iter().flat_map(|b| &b.leitungen);
            let nummern: BTreeSet<&str> = l.map(|l| l.nummer.as_str()).collect();
            let nummern = nummern.into_iter().filter(|n| !n.is_empty());
            nummern
                .flat_map(|n| [n.to_string(), n.to_string()])
                .collect()
        }
    }
}

/// Bögen A4 hoch, Etiketten mit dünnem Schneiderand.
pub fn boegen(texte: &[String], breite: f64, hoehe: f64) -> Vec<Blattbild> {
    let (b, h) = (breite.clamp(3.0, 190.0), hoehe.clamp(3.0, 277.0));
    let (rand, papier) = (10.0, (210.0, 297.0));
    let spalten = ((papier.0 - 2.0 * rand) / b).floor().max(1.0) as usize;
    let zeilen = ((papier.1 - 2.0 * rand) / h).floor().max(1.0) as usize;
    let bogen = |(nr, liste): (usize, &[String])| {
        let mut e = Vec::new();
        for (i, t) in liste.iter().enumerate() {
            let (x, y) = (
                rand + b * (i % spalten) as f64,
                rand + h * (i / spalten) as f64,
            );
            e.push(Element::Linie {
                punkte: vec![(x, y), (x + b, y), (x + b, y + h), (x, y + h)],
                breite: 0.1,
                farbe: (170, 170, 170),
                geschlossen: true,
                fuellung: None,
            });
            let n = t.lines().count().max(1) as f64;
            let laengste = t.lines().map(|z| z.chars().count()).max().unwrap_or(1);
            // Schrift so groß, dass Breite und Höhe passen
            let platz = (h * 0.75 / n).min(b * 0.9 / (laengste.max(1) as f64 * 0.62));
            for (z, zeile) in t.lines().enumerate() {
                let mitte = y + h / 2.0 + (z as f64 - (n - 1.0) / 2.0) * platz;
                e.push(Element::Text {
                    position: (x + b / 2.0, mitte),
                    text: zeile.into(),
                    hoehe: platz,
                    farbe: TINTE,
                    waagerecht: Waagerecht::Mitte,
                    senkrecht: Senkrecht::Mitte,
                });
            }
        }
        Blattbild {
            name: format!("Etiketten {}", nr + 1),
            breite_mm: papier.0,
            hoehe_mm: papier.1,
            elemente: e,
        }
    };
    texte
        .chunks(spalten * zeilen)
        .enumerate()
        .map(bogen)
        .collect()
}

/// Für Etikettendrucker: ein Etikett je Zeile.
pub fn als_csv(texte: &[String]) -> String {
    let zeilen: Vec<Vec<String>> = texte
        .iter()
        .map(|t| t.lines().map(str::to_string).collect())
        .collect();
    ecad_core::stueckliste::csv(&["Zeile 1", "Zeile 2"], &zeilen)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beispiel_etiketten() {
        let mut p = Projekt::neu("T");
        crate::beispiel_blatt(&mut p).unwrap();
        let g = texte(&p, Art::Geraete);
        assert!(g.contains(&"-Q1".to_string()));
        assert_eq!(
            g.iter().filter(|t| *t == "-Q2").count(),
            1,
            "einmal je Gerät"
        );
        assert_eq!(texte(&p, Art::Klemmen), ["-X1", "1", "2", "3"]);
        assert_eq!(texte(&p, Art::Kabel), ["-W1\n-M1", "-W1\n-X1"]);
        // 38 × 55 kleine Etiketten je Bogen
        let viele: Vec<String> = (0..3000).map(|i| i.to_string()).collect();
        assert_eq!(boegen(&viele, 5.0, 5.0).len(), 2);
        assert_eq!(als_csv(&texte(&p, Art::Kabel)).lines().count(), 3);
    }
}
