//! Beschriftung der Potenzialschienen (Bildschirm und PDF gleich).

use super::{Senkrecht as S, Waagerecht as W};
use crate::{Blatt, Laenge, Punkt, Schiene, SchienenVerweis};

/// Kürzere Schienen haben keinen Platz für Texte an beiden Enden.
const KURZ: Laenge = Laenge::mm(30);

/// Ein Text an einer Schiene.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchienenText {
    pub position: Punkt,
    pub text: String,
    /// Name des Potenzials (in dessen Farbe) oder Seitenverweis
    pub ist_name: bool,
    pub waagerecht: W,
    pub senkrecht: S,
}

impl SchienenText {
    /// Texthöhe in mm.
    pub fn hoehe(&self) -> f64 {
        if self.ist_name { 2.5 } else { 2.2 }
    }
}

/// Lange Schiene: Name und Verweis an beiden Enden.
/// Kurze Schiene: Name einmal in der Mitte, Verweise in den Zeilen danach,
/// auf der Seite ohne Leitung.
pub fn schienen_texte(
    blatt: &Blatt,
    s: &Schiene,
    verweis: Option<&SchienenVerweis>,
) -> Vec<SchienenText> {
    let (links, rechts) = verweis.map_or(("", ""), |v| (v.links.as_str(), v.rechts.as_str()));
    let abstand = Laenge::mm_f(0.4);
    let mut texte = Vec::new();
    let mut dazu = |x: Laenge, y: Laenge, text: &str, ist_name, waagerecht, senkrecht| {
        if !text.is_empty() {
            texte.push(SchienenText {
                position: Punkt::neu(x, y),
                text: text.to_string(),
                ist_name,
                waagerecht,
                senkrecht,
            });
        }
    };
    if s.bis - s.von >= KURZ {
        let y = s.y - abstand;
        let (eins, neun) = (Laenge::mm(1), Laenge::mm(9));
        dazu(s.von + eins, y, &s.potenzial, true, W::Links, S::Unten);
        dazu(s.bis - eins, y, &s.potenzial, true, W::Rechts, S::Unten);
        dazu(s.von + neun, y, links, false, W::Links, S::Unten);
        dazu(s.bis - neun, y, rechts, false, W::Rechts, S::Unten);
        return texte;
    }
    // Kommt eine Leitung von oben, steht der Text unter der Schiene
    let von_oben = blatt.leitungen.iter().any(|l| {
        let n = l.punkte.len();
        [
            (l.punkte[0], l.punkte[1]),
            (l.punkte[n - 1], l.punkte[n - 2]),
        ]
        .iter()
        .any(|(ende, davor)| ende.y == s.y && ende.x >= s.von && ende.x <= s.bis && davor.y < s.y)
    });
    let x = Laenge((s.von.0 + s.bis.0) / 2);
    let mut zeilen = vec![(s.potenzial.as_str(), true), (links, false)];
    if rechts != links {
        zeilen.push((rechts, false));
    }
    zeilen.retain(|(t, _)| !t.is_empty());
    for (i, (text, ist_name)) in zeilen.into_iter().enumerate() {
        let weg = abstand + Laenge::mm_f(3.2 * i as f64);
        if von_oben {
            dazu(x, s.y + weg, text, ist_name, W::Mitte, S::Oben);
        } else {
            dazu(x, s.y - weg, text, ist_name, W::Mitte, S::Unten);
        }
    }
    texte
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Projekt;

    #[test]
    fn kurze_schiene_hat_namen_nur_einmal() {
        let mut p = Projekt::neu("Test");
        let b = p.blatt_anlegen("1");
        p.schiene_setzen(b, "L1", Laenge::mm(100)).unwrap();
        let s = &mut p.blaetter[0].schienen[0];
        let v = SchienenVerweis {
            schiene: s.id,
            links: String::new(),
            rechts: "3.A1".into(),
            links_auto: None,
            rechts_auto: None,
        };
        let namen = |p: &Projekt| {
            let b = &p.blaetter[0];
            schienen_texte(b, &b.schienen[0], Some(&v))
        };
        assert_eq!(namen(&p).len(), 3);
        p.blaetter[0].schienen[0].von = Laenge::mm(50);
        p.blaetter[0].schienen[0].bis = Laenge::mm(58);
        let t = namen(&p);
        assert_eq!(t.len(), 2);
        assert!(t[1].position.y < t[0].position.y && t[0].position.y < Laenge::mm(100));
        // Leitung von oben: Texte nach unten
        p.leitung_ziehen(b, &[Punkt::mm(54, 60), Punkt::mm(54, 100)])
            .unwrap();
        let t = namen(&p);
        assert!(t[1].position.y > t[0].position.y && t[0].position.y > Laenge::mm(100));
    }
}
