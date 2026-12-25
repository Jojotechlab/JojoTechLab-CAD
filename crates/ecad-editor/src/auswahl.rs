//! Auswahl: Was liegt unter der Maus? Und Hilfen zum Leitung-Zeichnen.

use ecad_core::{Id, Laenge, Projekt, Punkt};

/// Getroffenes Objekt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Treffer {
    Bauteil(Id),
    Leitung(Id),
    /// Raum im Grundriss (nur über seinen Rand oder Namen zu treffen)
    Raum(Id),
    /// Freier Text
    Text(Id),
}

/// Rechteck (min, max) um ein Bauteil auf dem Blatt.
pub fn bauteil_grenzen(projekt: &Projekt, teil: &ecad_core::Bauteil) -> (Punkt, Punkt) {
    let drei = Punkt::mm(3, 3);
    let mut min = teil.lage.position - drei;
    let mut max = teil.lage.position + drei;
    if let Some(s) = projekt.symbole.get(&teil.symbol) {
        let formen = s.grafik.iter().map(|f| f.platzieren(&teil.lage).grenzen());
        let pins = s
            .pins
            .iter()
            .map(|p| teil.lage.anwenden(p.position))
            .map(|p| (p, p));
        for (a, b) in formen.chain(pins) {
            min = Punkt::neu(min.x.min(a.x), min.y.min(a.y));
            max = Punkt::neu(max.x.max(b.x), max.y.max(b.y));
        }
    }
    (min, max)
}

/// Abstand (in nm) von `p` zur Strecke a–b.
pub fn abstand_zu_strecke(p: Punkt, a: Punkt, b: Punkt) -> f64 {
    let (px, py) = (p.x.0 as f64, p.y.0 as f64);
    let (ax, ay) = (a.x.0 as f64, a.y.0 as f64);
    let (bx, by) = (b.x.0 as f64, b.y.0 as f64);
    let (dx, dy) = (bx - ax, by - ay);
    let laenge2 = dx * dx + dy * dy;
    let t = if laenge2 == 0.0 {
        0.0
    } else {
        (((px - ax) * dx + (py - ay) * dy) / laenge2).clamp(0.0, 1.0)
    };
    let (qx, qy) = (ax + t * dx, ay + t * dy);
    ((px - qx).powi(2) + (py - qy).powi(2)).sqrt()
}

/// Was liegt bei `p`? Leitungen zuerst (sie sind dünn und liegen oft an Bauteilen),
/// dann Bauteile. Bei mehreren Bauteilen gewinnt das zuletzt gesetzte (liegt oben).
pub fn treffer(projekt: &Projekt, blatt: Id, p: Punkt, toleranz: Laenge) -> Option<Treffer> {
    let b = projekt.blatt(blatt)?;
    let tol = toleranz.0 as f64;
    let leitung = b
        .leitungen
        .iter()
        .filter_map(|l| {
            let d = l
                .strecken()
                .map(|(a, c)| abstand_zu_strecke(p, a, c))
                .fold(f64::INFINITY, f64::min);
            (d <= tol).then_some((d, l.id))
        })
        .min_by(|x, y| x.0.total_cmp(&y.0));
    if let Some((_, id)) = leitung {
        return Some(Treffer::Leitung(id));
    }
    // Texte sind klein: vor den Bauteilen prüfen
    let text = b.texte.iter().rev().find(|t| {
        let (min, max) = t.grenzen();
        (min.x..=max.x).contains(&p.x) && (min.y..=max.y).contains(&p.y)
    });
    if let Some(t) = text {
        return Some(Treffer::Text(t.id));
    }
    let teil = b
        .bauteile
        .iter()
        .rev()
        .find(|t| {
            let (min, max) = bauteil_grenzen(projekt, t);
            p.x.0 >= min.x.0 - toleranz.0
                && p.x.0 <= max.x.0 + toleranz.0
                && p.y.0 >= min.y.0 - toleranz.0
                && p.y.0 <= max.y.0 + toleranz.0
        })
        .map(|t| Treffer::Bauteil(t.id));
    if teil.is_some() {
        return teil;
    }
    // Raum: Klick auf eine Wand (Rand) oder auf das Namensfeld oben links
    b.raeume
        .iter()
        .find(|r| {
            let ecken = [
                r.min,
                Punkt::neu(r.max.x, r.min.y),
                r.max,
                Punkt::neu(r.min.x, r.max.y),
                r.min,
            ];
            let wand = ecken
                .windows(2)
                .any(|w| abstand_zu_strecke(p, w[0], w[1]) <= tol);
            let name = p.x >= r.min.x
                && p.x.0 <= r.min.x.0 + Laenge::mm(25).0
                && p.y >= r.min.y
                && p.y.0 <= r.min.y.0 + Laenge::mm(8).0;
            wand || name
        })
        .map(|r| Treffer::Raum(r.id))
}

/// Nächster Punkt einer Leitung: nur waagerecht ODER senkrecht vom letzten Punkt aus
/// (je nachdem, wohin die Maus weiter zeigt).
pub fn rechtwinklig(von: Punkt, maus: Punkt) -> Punkt {
    let dx = (maus.x.0 - von.x.0).abs();
    let dy = (maus.y.0 - von.y.0).abs();
    if dx >= dy {
        Punkt::neu(maus.x, von.y)
    } else {
        Punkt::neu(von.x, maus.y)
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
        p.leitung_ziehen(b, &[Punkt::mm(50, 55), Punkt::mm(50, 80)])
            .unwrap();
        (p, b)
    }

    #[test]
    fn treffer_findet_bauteil_und_leitung() {
        let (p, b) = plan();
        let tol = Laenge::mm(1);
        let e1 = p.bauteil("-E1").unwrap().id;
        let l = p.blaetter[0].leitungen[0].id;
        assert_eq!(
            treffer(&p, b, Punkt::mm(51, 49), tol),
            Some(Treffer::Bauteil(e1))
        );
        assert_eq!(
            treffer(&p, b, Punkt::mm(50, 70), tol),
            Some(Treffer::Leitung(l))
        );
        assert_eq!(
            treffer(&p, b, Punkt::mm(51, 70), tol),
            Some(Treffer::Leitung(l))
        );
        assert_eq!(treffer(&p, b, Punkt::mm(53, 70), tol), None);
        assert_eq!(treffer(&p, b, Punkt::mm(200, 200), tol), None);
    }

    #[test]
    fn abstand_zur_strecke() {
        let a = Punkt::mm(0, 0);
        let b = Punkt::mm(10, 0);
        assert_eq!(abstand_zu_strecke(Punkt::mm(5, 3), a, b), 3_000_000.0);
        assert_eq!(abstand_zu_strecke(Punkt::mm(13, 4), a, b), 5_000_000.0);
        assert_eq!(abstand_zu_strecke(Punkt::mm(3, 4), a, a), 5_000_000.0);
    }

    #[test]
    fn leitung_nur_rechtwinklig() {
        let von = Punkt::mm(10, 10);
        assert_eq!(rechtwinklig(von, Punkt::mm(30, 12)), Punkt::mm(30, 10));
        assert_eq!(rechtwinklig(von, Punkt::mm(12, 40)), Punkt::mm(10, 40));
    }
}
