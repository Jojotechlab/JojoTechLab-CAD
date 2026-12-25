//! Einfache Tabellen als Druckseiten (A4), für Sicherungsplan und Prüfprotokoll.

use ecad_core::blattbild::{Blattbild, Element, Senkrecht, TINTE, Waagerecht};

/// Seite mit Titel, Kopfzeilen und einer Tabelle, die bei Bedarf weitergeht.
pub(crate) struct Tabelle<'a> {
    pub titel: &'a str,
    /// Zeilen unter dem Titel
    pub kopf: Vec<String>,
    /// (Überschrift, Breite in mm)
    pub spalten: &'a [(&'a str, f64)],
    pub zeilen: Vec<Vec<String>>,
    /// Zeilen am Ende der letzten Seite
    pub fuss: Vec<String>,
    /// A4 quer statt hoch
    pub quer: bool,
    pub zeilenhoehe: f64,
}

const RAND: f64 = 15.0;

pub(crate) fn text(e: &mut Vec<Element>, (x, y): (f64, f64), t: &str, hoehe: f64) {
    e.push(Element::Text {
        position: (x, y),
        text: t.into(),
        hoehe,
        farbe: TINTE,
        waagerecht: Waagerecht::Links,
        senkrecht: Senkrecht::Mitte,
    });
}

fn linie(e: &mut Vec<Element>, a: (f64, f64), b: (f64, f64), breite: f64) {
    e.push(Element::Linie {
        punkte: vec![a, b],
        breite,
        farbe: TINTE,
        geschlossen: false,
        fuellung: None,
    });
}

impl Tabelle<'_> {
    pub fn seiten(&self) -> Vec<Blattbild> {
        let (b, h) = if self.quer {
            (297.0, 210.0)
        } else {
            (210.0, 297.0)
        };
        let oben = RAND + 12.0 + 5.5 * self.kopf.len() as f64 + 4.0;
        let unten = h - RAND - 5.0 * self.fuss.len() as f64 - 6.0;
        let je_seite = ((unten - oben) / self.zeilenhoehe).floor() as usize - 1;
        let teile: Vec<&[Vec<String>]> = if self.zeilen.is_empty() {
            vec![&[]]
        } else {
            self.zeilen.chunks(je_seite.max(1)).collect()
        };
        let anzahl = teile.len();
        let seite = |(nr, zeilen): (usize, &[Vec<String>])| {
            let mut e = Vec::new();
            text(&mut e, (RAND, RAND + 4.0), self.titel, 7.0);
            for (i, k) in self.kopf.iter().enumerate() {
                text(&mut e, (RAND, RAND + 13.0 + 5.5 * i as f64), k, 3.8);
            }
            let ende = self.gitter(&mut e, oben, zeilen);
            if nr + 1 == anzahl {
                for (i, f) in self.fuss.iter().enumerate() {
                    text(&mut e, (RAND, ende + 6.0 + 5.0 * i as f64), f, 3.4);
                }
            }
            if anzahl > 1 {
                let t = format!("Seite {} von {anzahl}", nr + 1);
                text(&mut e, (b - RAND - 25.0, h - 8.0), &t, 3.2);
            }
            Blattbild {
                name: self.titel.into(),
                breite_mm: b,
                hoehe_mm: h,
                elemente: e,
            }
        };
        teile.into_iter().enumerate().map(seite).collect()
    }

    /// Kopfzeile, Zeilen und Linien. Gibt die untere Kante zurück.
    fn gitter(&self, e: &mut Vec<Element>, oben: f64, zeilen: &[Vec<String>]) -> f64 {
        let zh = self.zeilenhoehe;
        let breite: f64 = self.spalten.iter().map(|(_, b)| b).sum();
        let ende = oben + zh * (zeilen.len() + 1) as f64;
        let mut x = RAND;
        for (s, (name, b)) in self.spalten.iter().enumerate() {
            text(e, (x + 1.5, oben + zh / 2.0), name, 3.4);
            for (z, zeile) in zeilen.iter().enumerate() {
                let t = zeile.get(s).map_or("", String::as_str);
                // Lange Texte kleiner schreiben statt überlaufen lassen
                let passt = (b - 2.5) / (t.chars().count().max(1) as f64 * 0.55);
                let y = oben + zh * (z as f64 + 1.5);
                text(e, (x + 1.5, y), t, passt.clamp(1.8, 3.8));
            }
            linie(e, (x, oben), (x, ende), 0.18);
            x += b;
        }
        linie(e, (x, oben), (x, ende), 0.18);
        for z in 0..=zeilen.len() + 1 {
            let y = oben + zh * z as f64;
            let dick = if z <= 1 { 0.5 } else { 0.18 };
            linie(e, (RAND, y), (RAND + breite, y), dick);
        }
        ende
    }
}
