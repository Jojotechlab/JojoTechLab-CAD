//! Einstellwert für den Motorschutz aus dem Typenschild.
//!
//! ⚠ Sicherheitsrelevant und nur ein Vorschlag: Üblich ist der Nennstrom vom
//! Typenschild. Bei Stern-Dreieck mit Relais im Strang gilt 0,58 × Nennstrom.
//! Den Wert legt eine Elektrofachkraft fest.

use std::collections::BTreeSet;

use ecad_core::{Bauteil, Netzliste, Projekt};

/// Angabe am Motor: Nennstrom in A vom Typenschild (passend zur Schaltung).
pub const STROM: &str = "strom";
/// Angabe am Schutzgerät: eingestellter Wert in A.
pub const EINSTELLUNG: &str = "einstellung";
/// Felder des Typenschilds: (Name der Angabe, Anzeige).
pub const TYPENSCHILD: [(&str, &str); 5] = [
    (STROM, "Nennstrom A"),
    ("leistung", "Leistung kW"),
    ("spannung", "Spannung V"),
    ("cos_phi", "cos φ"),
    ("drehzahl", "Drehzahl 1/min"),
];

pub fn ist_motor(symbol: &str) -> bool {
    matches!(symbol, "motor" | "motor_6")
}

pub fn ist_schutz(symbol: &str) -> bool {
    matches!(symbol, "motorschutz" | "ueberlastrelais")
}

/// Schutzgerät und der Motor dahinter.
#[derive(Debug, Clone, PartialEq)]
pub struct Zuordnung {
    pub blatt: usize,
    pub motor: String,
    pub schutz: String,
    /// Nennstrom in A, wenn am Motor eingetragen
    pub strom: Option<f64>,
    pub eingestellt: Option<f64>,
}

/// Zahl mit Komma oder Punkt lesen.
pub fn zahl(text: &str) -> Option<f64> {
    let t = text.trim().trim_end_matches('A').trim().replace(',', ".");
    t.parse().ok().filter(|z: &f64| z.is_finite() && *z > 0.0)
}

/// Zu jedem Motor das Schutzgerät im selben Strompfad suchen
/// (durch Schütze und Klemmen hindurch, nicht über Schienen).
pub fn zuordnen(projekt: &Projekt, netze: &[Netzliste]) -> Vec<Zuordnung> {
    let mut v = Vec::new();
    for (i, (blatt, liste)) in projekt.blaetter.iter().zip(netze).enumerate() {
        for motor in blatt.bauteile.iter().filter(|t| ist_motor(&t.symbol)) {
            let mut gesehen: BTreeSet<&str> = BTreeSet::from([motor.kennzeichen.as_str()]);
            let mut offen: Vec<&Bauteil> = vec![motor];
            while let Some(t) = offen.pop() {
                let nachbarn = liste
                    .netze
                    .iter()
                    .filter(|n| n.potenziale.is_empty())
                    .filter(|n| n.anschluesse.iter().any(|a| a.kennzeichen == t.kennzeichen))
                    .flat_map(|n| &n.anschluesse);
                for a in nachbarn {
                    if !gesehen.insert(&a.kennzeichen) {
                        continue;
                    }
                    let teil = blatt.bauteile.iter().find(|x| {
                        x.kennzeichen == a.kennzeichen
                            && projekt.pins_von(x).contains(&a.pin.as_str())
                    });
                    let Some(x) = teil else { continue };
                    if ist_schutz(&x.symbol) {
                        let wert = |t: &Bauteil, n: &str| t.daten.get(n).and_then(|w| zahl(w));
                        v.push(Zuordnung {
                            blatt: i + 1,
                            motor: motor.kennzeichen.clone(),
                            schutz: x.kennzeichen.clone(),
                            strom: wert(motor, STROM),
                            eingestellt: wert(x, EINSTELLUNG),
                        });
                    }
                    if matches!(
                        x.symbol.as_str(),
                        "hauptkontakte" | "klemme" | "ueberlastrelais"
                    ) {
                        offen.push(x);
                    }
                }
            }
        }
    }
    v
}

/// Hinweise: eingestellter Wert passt nicht zum Nennstrom.
pub fn pruefen(projekt: &Projekt, netze: &[Netzliste]) -> Vec<(usize, String)> {
    zuordnen(projekt, netze)
        .into_iter()
        .filter_map(|z| {
            let (strom, wert) = (z.strom?, z.eingestellt?);
            (wert > strom * 1.001).then(|| {
                let t = format!(
                    "{} ist auf {wert} A eingestellt, Motor {} hat nur {strom} A Nennstrom \
                     (Motor wird nicht richtig geschützt)",
                    z.schutz, z.motor
                );
                (z.blatt, t.replace('.', ","))
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecad_core::alle_netzlisten;

    #[test]
    fn findet_schutz_durch_schuetz_und_warnt() {
        let mut p = Projekt::neu("T");
        crate::beispiel_blatt(&mut p).unwrap();
        let z = zuordnen(&p, &alle_netzlisten(&p));
        assert_eq!(z.len(), 1);
        assert_eq!((z[0].motor.as_str(), z[0].schutz.as_str()), ("-M1", "-Q1"));
        let id = |p: &Projekt, s: &str| {
            let mut t = p.blaetter.iter().flat_map(|b| &b.bauteile);
            t.find(|t| t.symbol == s).unwrap().id
        };
        let (m, q) = (id(&p, "motor"), id(&p, "motorschutz"));
        p.daten_setzen(m, STROM, "4,9 A").unwrap();
        p.daten_setzen(q, EINSTELLUNG, "4,9").unwrap();
        assert!(pruefen(&p, &alle_netzlisten(&p)).is_empty());
        p.daten_setzen(q, EINSTELLUNG, "6,3").unwrap();
        let h = pruefen(&p, &alle_netzlisten(&p));
        assert!(h[0].1.contains("6,3 A"), "{h:?}");
    }
}
