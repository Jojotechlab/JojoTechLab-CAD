//! Texte an einem Bauteil: Anschlussnummern, Kennzeichen und die Zeilen darunter.
//! Eine Stelle für Bildschirm und Ausgabe (PDF, PNG, DXF): beides sieht gleich aus.

use super::{Senkrecht as S, Waagerecht as W};
use crate::geraete::Leistenanfang;
use crate::{Bauteil, Drehung, KontaktEintrag, Laenge, Lage, Punkt, SymbolArt, SymbolDef};

/// Ein Text an einem Bauteil.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BauteilText<'a> {
    pub position: Punkt,
    pub text: &'a str,
    /// Texthöhe in mm
    pub hoehe: f64,
    /// Stromkreis: blau statt schwarz
    pub blau: bool,
    pub waagerecht: W,
    pub senkrecht: S,
}

/// Was die Texte sonst noch brauchen.
pub struct Angaben<'a> {
    /// Rechter Rand des Symbols auf dem Blatt: daneben steht das Kennzeichen
    pub rechts: Laenge,
    /// Keine Anschlussnummern (z. B. Haus-Symbole)
    pub ohne_nummern: bool,
    /// Für Klemmen: Nur die erste zeigt den Namen der Leiste
    pub anfang: &'a Leistenanfang<'a>,
    /// Kontaktspiegel unter einer Spule (leer = keiner)
    pub spiegel: &'a [KontaktEintrag],
    /// Querverweis ("" = keiner)
    pub querverweis: &'a str,
}

/// Alle Texte an einem Bauteil, von oben nach unten. Ergebnis: Unterkante der
/// Zeilen unter dem Kennzeichen, darunter ist Platz.
pub fn bauteil_texte(
    symbol: &SymbolDef,
    teil: &Bauteil,
    angaben: &Angaben,
    mut dazu: impl FnMut(BauteilText),
) -> Laenge {
    let mut text = |position, text: &str, hoehe, waagerecht, senkrecht, blau| {
        if !text.is_empty() {
            dazu(BauteilText {
                position,
                text,
                hoehe,
                blau,
                waagerecht,
                senkrecht,
            });
        }
    };
    let klemme = symbol.art == SymbolArt::Klemme;
    if !symbol.grafik.is_empty() && !klemme && !angaben.ohne_nummern {
        for pin in &symbol.pins {
            if pin.name_zeigen {
                let (p, w) = am_anschluss(&teil.lage, pin.position, false);
                text(p, &pin.name, 1.8, w, S::Mitte, false);
            }
            if !pin.nummer_aus {
                let (p, w) = am_anschluss(&teil.lage, pin.position, true);
                text(p, teil.pin_nummer(pin), 1.8, w, S::Mitte, false);
            }
        }
    }
    let pos = teil.lage.position;
    let x = angaben.rechts + Laenge::mm_f(1.5);
    if klemme {
        // Klemme: rechts die Nummer, links einmal die Leiste ("-X1  1 2 3")
        let (leiste, nummer) = teil
            .kennzeichen
            .rsplit_once(':')
            .unwrap_or((teil.kennzeichen.as_str(), ""));
        text(Punkt::neu(x, pos.y), nummer, 2.0, W::Links, S::Mitte, false);
        if angaben.anfang.ist_anfang(leiste, pos) {
            let p = pos - Punkt::mm_f(2.5, 0.0);
            text(p, leiste, 2.5, W::Rechts, S::Mitte, false);
        }
    } else {
        let k = &teil.kennzeichen;
        text(Punkt::neu(x, pos.y), k, 2.5, W::Links, S::Mitte, false);
    }
    // Unter dem Kennzeichen, Zeile für Zeile: Wert ("1k"), Stromkreis,
    // Kontaktspiegel (Spule), Querverweis (Kontakt, Grundriss <-> Stromlaufplan)
    let mut y = pos.y + Laenge::mm_f(2.0);
    if let Some(w) = teil.wert().filter(|_| !klemme) {
        let p = Punkt::neu(x, y + Laenge::mm_f(0.75));
        text(p, w, 2.2, W::Links, S::Mitte, false);
        y = y + Laenge::mm_f(2.5);
    }
    if let Some(k) = &teil.stromkreis {
        let p = Punkt::neu(x, y + Laenge::mm_f(0.75));
        text(p, k, 2.0, W::Links, S::Mitte, true);
        y = y + Laenge::mm_f(2.25);
    }
    for k in angaben.spiegel {
        let art = match k.art {
            SymbolArt::Oeffner => "Ö",
            _ => "S",
        };
        let inhalt = format!("{art}  {}  {}", k.pins, k.verweis);
        text(Punkt::neu(x, y), &inhalt, 2.2, W::Links, S::Oben, false);
        y = y + Laenge::mm(3);
    }
    let v = angaben.querverweis;
    text(Punkt::neu(x, y), v, 2.2, W::Links, S::Oben, false);
    if v.is_empty() { y } else { y + Laenge::mm(3) }
}

/// Platz für den Text an einem Anschluss: Nummer links, Name rechts davon (so wie
/// das Symbol gezeichnet ist). Gedreht und gespiegelt geht der Platz mit, der Text
/// bleibt waagerecht und immer neben der Leitung.
fn am_anschluss(lage: &Lage, pin: Punkt, links: bool) -> (Punkt, W) {
    let seite = if links { -0.75 } else { 0.75 };
    let innen = if pin.y.0 < 0 { 1.75 } else { -1.75 };
    let p = lage.anwenden(pin);
    let d = lage.anwenden(pin + Punkt::mm_f(seite, innen)) - p;
    let ausrichtung = if d.x.0 < 0 { W::Rechts } else { W::Links };
    if matches!(lage.drehung, Drehung::Grad0 | Drehung::Grad180) {
        return (p + d, ausrichtung);
    }
    // Leitung waagerecht: Text darüber oder darunter, beginnt am Anschluss
    let rand = 0.5 * d.x.0.signum() as f64;
    let neben = 1.25 * d.y.0.signum() as f64;
    (p + Punkt::mm_f(rand, neben), ausrichtung)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lage in allen 8 Stellungen
    fn stellungen() -> Vec<Lage> {
        let mut liste = Vec::new();
        for gespiegelt in [false, true] {
            let mut lage = Lage::bei(Punkt::mm(100, 100));
            lage.gespiegelt = gespiegelt;
            for _ in 0..4 {
                liste.push(lage);
                lage.drehung = lage.drehung.weiter();
            }
        }
        liste
    }

    #[test]
    fn zeilen_stehen_untereinander() {
        let symbol = SymbolDef {
            name: "r".into(),
            kennbuchstabe: "R".into(),
            art: SymbolArt::Allgemein,
            pins: Vec::new(),
            grafik: Vec::new(),
            quelle: None,
            verbunden: Vec::new(),
            einpolig: false,
        };
        let mut p = crate::Projekt::neu("Test");
        p.symbol_hinzufuegen(symbol.clone()).unwrap();
        let blatt = p.blatt_anlegen("1");
        let lage = Lage::bei(Punkt::mm(50, 50));
        let id = p.bauteil_setzen(blatt, "r", "-R1", lage).unwrap();
        p.daten_setzen(id, crate::WERT, "1k").unwrap();
        let mut teil = p.bauteil("-R1").unwrap().clone();
        let zeilen = |teil: &Bauteil, querverweis: &str| {
            let angaben = Angaben {
                rechts: Laenge::mm(53),
                ohne_nummern: false,
                anfang: &Leistenanfang::neu(p.blatt(blatt).unwrap()),
                spiegel: &[],
                querverweis,
            };
            // (Text, oberer und unterer Rand)
            let mut liste = Vec::new();
            let unten = bauteil_texte(&symbol, teil, &angaben, |t| {
                let y = t.position.y.als_mm();
                let oben = match t.senkrecht {
                    S::Oben => y,
                    _ => y - t.hoehe / 2.0,
                };
                liste.push((t.text.to_string(), oben, oben + t.hoehe));
            });
            (liste, unten.als_mm())
        };
        let texte = |l: &[(String, f64, f64)]| -> Vec<String> {
            l.iter().map(|(t, _, _)| t.clone()).collect()
        };
        teil.stromkreis = Some("F1".into());
        let (liste, unten) = zeilen(&teil, "/2.3");
        assert_eq!(texte(&liste), ["-R1", "1k", "F1", "/2.3"]);
        for z in liste.windows(2) {
            assert!(z[0].2 < z[1].1, "überdeckt sich: {z:?}");
        }
        assert!(liste[3].2 <= unten);
        // Ohne Wert rückt alles nach oben, ein leerer Wert zählt nicht
        teil.daten.insert(crate::WERT.into(), " ".into());
        let (liste, hoeher) = zeilen(&teil, "");
        assert_eq!(texte(&liste), ["-R1", "F1"]);
        assert!(hoeher < unten);
    }

    #[test]
    fn nummern_stehen_immer_neben_der_leitung() {
        for lage in stellungen() {
            for (pin, links) in [(-5, true), (-5, false), (5, true), (5, false)] {
                let pin = Punkt::mm(0, pin);
                let (p, w) = am_anschluss(&lage, pin, links);
                let a = lage.anwenden(pin);
                let m = lage.position;
                // Kasten um den Text: 2 mm breit, 1,8 mm hoch
                let (x, y) = (p.x.als_mm(), p.y.als_mm());
                let (x0, x1) = match w {
                    W::Links => (x, x + 2.0),
                    _ => (x - 2.0, x),
                };
                let (y0, y1) = (y - 0.9, y + 0.9);
                let (ax, ay) = (a.x.als_mm(), a.y.als_mm());
                if a.x == m.x {
                    assert!(x1 < ax || x0 > ax, "auf der Leitung: {lage:?}");
                    assert!(y0 > ay.min(100.0) && y1 < ay.max(100.0));
                } else {
                    assert!(y1 < ay || y0 > ay, "auf der Leitung: {lage:?}");
                    assert!(x0 > ax.min(100.0) && x1 < ax.max(100.0));
                }
            }
        }
    }

    #[test]
    fn aufrecht_links_die_nummer_rechts_der_name() {
        let lage = Lage::bei(Punkt::mm(0, 0));
        let pin = Punkt::mm(0, -5);
        let nummer = (Punkt::mm_f(-0.75, -3.25), W::Rechts);
        assert_eq!(am_anschluss(&lage, pin, true), nummer);
        let name = (Punkt::mm_f(0.75, -3.25), W::Links);
        assert_eq!(am_anschluss(&lage, pin, false), name);
        // Gespiegelt tauschen beide die Seite: So ist Platz für den Kontakt
        let lage = Lage {
            gespiegelt: true,
            ..lage
        };
        assert_eq!(am_anschluss(&lage, pin, true), name);
    }
}
