//! Fang an Anschlusspunkten: Pins und Leitungsenden.
//!
//! Damit eine Leitung genau auf dem Pin endet (und nicht knapp daneben),
//! springt die Maus in der Nähe eines Anschlusses auf diesen Punkt.

use ecad_core::{Id, Laenge, Projekt, Punkt};

/// Art des Anschlusspunkts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anschluss {
    /// Pin eines Bauteils
    Pin(Punkt),
    /// Ende einer Leitung
    LeitungsEnde(Punkt),
}

impl Anschluss {
    /// Lage des Anschlusses auf dem Blatt.
    pub fn punkt(self) -> Punkt {
        match self {
            Anschluss::Pin(p) | Anschluss::LeitungsEnde(p) => p,
        }
    }
}

/// Alle Anschlusspunkte eines Blatts (Pins zuerst, dann Leitungsenden).
pub fn anschluesse(projekt: &Projekt, blatt: Id) -> Vec<Anschluss> {
    let Some(b) = projekt.blatt(blatt) else {
        return Vec::new();
    };
    let pins = b.bauteile.iter().flat_map(|t| {
        projekt
            .symbole
            .get(&t.symbol)
            .into_iter()
            .flat_map(|s| s.pins.iter())
            .map(|p| Anschluss::Pin(t.lage.anwenden(p.position)))
    });
    let enden = b
        .leitungen
        .iter()
        .flat_map(|l| l.enden())
        .map(Anschluss::LeitungsEnde);
    pins.chain(enden).collect()
}

/// Nächster Anschluss im Umkreis `radius` um `p`.
/// Bei gleichem Abstand gewinnt ein Pin vor einem Leitungsende.
pub fn anschluss_fang(projekt: &Projekt, blatt: Id, p: Punkt, radius: Laenge) -> Option<Anschluss> {
    let r = radius.0 as f64;
    anschluesse(projekt, blatt)
        .into_iter()
        .map(|a| {
            let q = a.punkt();
            let d = ((q.x.0 - p.x.0) as f64).hypot((q.y.0 - p.y.0) as f64);
            (d, a)
        })
        .filter(|(d, _)| *d <= r)
        // min_by nimmt bei Gleichstand das erste Element = Pin
        .min_by(|x, y| x.0.total_cmp(&y.0))
        .map(|(_, a)| a)
}

/// Punkte, die zur Leitung kommen, damit sie rechtwinklig von `von` bis genau `ziel` geht.
/// Liegen beide auf einer Linie: nur `ziel`. Sonst erst waagerecht, dann senkrecht.
pub fn weg_zum_ziel(von: Punkt, ziel: Punkt) -> Vec<Punkt> {
    if von == ziel {
        Vec::new()
    } else if von.x == ziel.x || von.y == ziel.y {
        vec![ziel]
    } else {
        vec![Punkt::neu(ziel.x, von.y), ziel]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecad_core::Lage;

    fn plan() -> (Projekt, Id) {
        let mut p = Projekt::neu("Test");
        for s in ecad_lib::grundsymbole() {
            p.symbol_hinzufuegen(s).unwrap();
        }
        let b = p.blatt_anlegen("1");
        p.bauteil_setzen(b, "lampe", "-E1", Lage::bei(Punkt::mm(50, 50)))
            .unwrap();
        (p, b)
    }

    #[test]
    fn fang_findet_pin_in_der_naehe() {
        let (p, b) = plan();
        let pins = anschluesse(&p, b);
        let Some(Anschluss::Pin(pin)) = pins.first().copied() else {
            panic!("Lampe hat keine Pins");
        };
        // 1 mm daneben: springt auf den Pin
        let nah = pin + Punkt::mm(1, 0);
        assert_eq!(
            anschluss_fang(&p, b, nah, Laenge::mm(2)),
            Some(Anschluss::Pin(pin))
        );
        // 5 mm daneben: kein Fang
        let weit = pin + Punkt::mm(5, 0);
        assert_eq!(anschluss_fang(&p, b, weit, Laenge::mm(2)), None);
    }

    #[test]
    fn fang_findet_leitungsende() {
        let (mut p, b) = plan();
        let a = Punkt::mm(10, 10);
        let e = Punkt::mm(20, 10);
        p.leitung_ziehen(b, &[a, e]).unwrap();
        assert_eq!(
            anschluss_fang(&p, b, Punkt::mm(21, 10), Laenge::mm(2)),
            Some(Anschluss::LeitungsEnde(e))
        );
    }

    #[test]
    fn weg_ist_rechtwinklig() {
        let a = Punkt::mm(0, 0);
        assert!(weg_zum_ziel(a, a).is_empty());
        assert_eq!(weg_zum_ziel(a, Punkt::mm(5, 0)), vec![Punkt::mm(5, 0)]);
        assert_eq!(
            weg_zum_ziel(a, Punkt::mm(5, 3)),
            vec![Punkt::mm(5, 0), Punkt::mm(5, 3)]
        );
    }

    /// Zwei Pins nur 0,5 mm auseinander: Fang trifft den nächsten,
    /// und jede Leitung verbindet genau ihren Pin (keine falsche Verbindung).
    #[test]
    fn pins_mit_halbem_millimeter_abstand() {
        use ecad_core::{PinDef, SymbolDef, netzliste};
        let mut p = Projekt::neu("Test");
        let pin = |n: &str, x: f64| PinDef {
            nummer: n.into(),
            position: Punkt::mm_f(x, 0.0),
            ..Default::default()
        };
        p.symbol_hinzufuegen(SymbolDef {
            name: "eng".into(),
            kennbuchstabe: "X".into(),
            art: Default::default(),
            pins: vec![pin("1", 0.0), pin("2", 0.5)],
            grafik: Vec::new(),
            quelle: None,
            verbunden: Vec::new(),
            einpolig: false,
        })
        .unwrap();
        let b = p.blatt_anlegen("1");
        p.bauteil_setzen(b, "eng", "-X1", Lage::bei(Punkt::mm(50, 50)))
            .unwrap();
        let r = Laenge::mm_f(1.5);
        // Maus knapp neben Pin 2 (0,15 mm) -> Pin 2, nicht Pin 1
        let a2 = anschluss_fang(&p, b, Punkt::mm_f(50.65, 50.0), r).unwrap();
        assert_eq!(a2.punkt(), Punkt::mm_f(50.5, 50.0));
        let a1 = anschluss_fang(&p, b, Punkt::mm_f(49.9, 50.0), r).unwrap();
        assert_eq!(a1.punkt(), Punkt::mm(50, 50));
        // Je eine Leitung senkrecht nach unten an jeden Pin
        for a in [a1, a2] {
            let start = Punkt::neu(a.punkt().x, Laenge::mm(70));
            let mut punkte = vec![start];
            punkte.extend(weg_zum_ziel(start, a.punkt()));
            p.leitung_ziehen(b, &punkte).unwrap();
        }
        let nl = netzliste(&p, b).unwrap();
        // Zwei getrennte Netze mit je genau einem Pin
        assert_eq!(nl.netze.len(), 2);
        for n in &nl.netze {
            assert_eq!(n.anschluesse.len(), 1, "{:?}", n.anschluesse);
            assert_eq!(n.leitungen.len(), 1);
        }
        assert!(nl.offene_pins.is_empty());
    }
}
