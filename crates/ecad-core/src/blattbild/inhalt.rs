//! Inhalt eines Blatts: Schienen, Räume, Leitungen, Bauteile mit Texten.
//! Folgt der Bildschirm-Darstellung (elektrocad-app, zeichenflaeche.rs).

use super::{Element, GRAU, Rgb, Senkrecht as S, TINTE, Waagerecht as W, mm, text};
use crate::geraete::Leistenanfang;
use crate::grafik::Form;
use crate::{Id, Laenge, Projekt, Punkt, SymbolArt, geometrie, strecken};

/// Strichbreiten in mm.
const SCHIENE: f64 = 0.5;
const STRICH: f64 = 0.35;
const WAND: f64 = 0.8;

pub(super) fn inhalt(
    e: &mut Vec<Element>,
    projekt: &Projekt,
    geraete: &crate::Geraete,
    blatt: Id,
    ohne_nummern: &dyn Fn(&str) -> bool,
    (kontext, verborgen): (&crate::variablen::Kontext, &crate::Verborgen),
) {
    let Some(b) = projekt.blatt(blatt) else {
        return;
    };
    let farbe_von = |name: &str| -> Rgb {
        projekt
            .potenzial(name)
            .map(|p| (p.farbe.0, p.farbe.1, p.farbe.2))
            .unwrap_or(TINTE)
    };

    // Potenzialschienen: farbige Linie, Name links und rechts, Seitenverweise
    let verweise = crate::schienen_verweise(projekt, blatt);
    for s in b.schienen.iter().filter(|s| !verborgen.ist(s.id)) {
        let (a, z) = s.strecke();
        let farbe = farbe_von(&s.potenzial);
        e.push(linie(vec![mm(a), mm(z)], SCHIENE, farbe));
        let v = verweise.iter().find(|v| v.schiene == s.id);
        for t in super::schienen_texte(b, s, v) {
            let farbe = if t.ist_name { farbe } else { TINTE };
            e.extend(text(
                mm(t.position),
                &t.text,
                t.hoehe(),
                farbe,
                t.waagerecht,
                t.senkrecht,
            ));
        }
    }
    // Verbindungspunkte: Leitungsende auf einer Schiene
    for l in b.leitungen.iter().filter(|l| !verborgen.ist(l.id)) {
        for ende in l.enden() {
            if let Some(s) = b.schienen.iter().find(|s| {
                let (a, z) = s.strecke();
                geometrie::auf_strecke(ende, a, z)
            }) {
                e.push(scheibe(mm(ende), 0.8, farbe_von(&s.potenzial)));
            }
        }
    }

    // Räume (Grundriss): hell gefüllt, dicke Wände, Name + Fläche
    let massstab = b.massstab.unwrap_or(1);
    for raum in &b.raeume {
        let r = crate::Rechteck {
            min: raum.min,
            max: raum.max,
        };
        let mut wand = super::rechteck(r, WAND, Some((240, 232, 215)));
        if let Element::Linie { farbe, .. } = &mut wand {
            *farbe = (70, 70, 70);
        }
        e.push(wand);
        let titel = format!(
            "{}  {} m²",
            raum.name,
            crate::grundriss::zahl(raum.flaeche_m2(massstab), 1)
        );
        let p = mm(raum.min);
        e.extend(text(
            (p.0 + 2.0, p.1 + 3.0),
            &titel,
            2.5,
            GRAU,
            W::Links,
            S::Mitte,
        ));
    }

    // Leitungen: übereinanderliegende Strecken nur einmal
    let alle: Vec<(Punkt, Punkt)> = b
        .leitungen
        .iter()
        .filter(|l| !verborgen.ist(l.id))
        .flat_map(|l| l.strecken())
        .collect();
    for (a, z) in strecken::vereinigen(&alle) {
        e.push(linie(vec![mm(a), mm(z)], STRICH, TINTE));
    }
    // Abzweig Leitung auf Leitung
    for p in crate::verzweigung::verbindungspunkte(projekt, blatt) {
        if !alle.iter().any(|(a, z)| geometrie::auf_strecke(p, *a, *z)) {
            continue; // Leitung ist ausgeblendet
        }
        e.push(scheibe(mm(p), 0.8, TINTE));
    }
    // Leitungsdaten (Nummer, Farbe, Querschnitt) an der längsten Strecke
    let beschriftet = |l: &&crate::Leitung| !verborgen.beschriftung && !verborgen.ist(l.id);
    for l in b.leitungen.iter().filter(beschriftet) {
        let teile: Vec<&str> = [&l.nummer, &l.farbe, &l.querschnitt]
            .into_iter()
            .map(String::as_str)
            .filter(|t| !t.is_empty())
            .collect();
        let laengste = l
            .strecken()
            .max_by_key(|(a, z)| (a.x.0 - z.x.0).abs() + (a.y.0 - z.y.0).abs());
        let (Some((a, z)), false) = (laengste, teile.is_empty()) else {
            continue;
        };
        let m = (
            (a.x.als_mm() + z.x.als_mm()) / 2.0,
            (a.y.als_mm() + z.y.als_mm()) / 2.0,
        );
        let t = teile.join(" ");
        if a.x == z.x {
            e.extend(text((m.0 + 0.8, m.1), &t, 1.8, GRAU, W::Links, S::Mitte));
        } else {
            e.extend(text((m.0, m.1 - 0.8), &t, 1.8, GRAU, W::Mitte, S::Unten));
        }
    }

    let anfang = Leistenanfang::neu(b);
    for teil in b.bauteile.iter().filter(|t| !verborgen.ist(t.id)) {
        let verweise = !verborgen.querverweise;
        bauteil(e, projekt, geraete, &anfang, teil, ohne_nummern, verweise);
    }
    // Freie Texte
    if !verborgen.beschriftung {
        for t in &b.texte {
            let inhalt = crate::variablen::ersetzen(&t.text, kontext, &projekt.variablen);
            for (p, zeile) in t.zeilen(&inhalt) {
                let hoehe = t.hoehe.als_mm();
                e.extend(text(mm(p), zeile, hoehe, TINTE, W::Links, S::Mitte));
            }
        }
    }
}

/// Ein Bauteil: Symbol, Anschlussnummern, Kennzeichen, Spiegel/Querverweis.
fn bauteil(
    e: &mut Vec<Element>,
    projekt: &Projekt,
    geraete: &crate::Geraete,
    anfang: &Leistenanfang,
    teil: &crate::Bauteil,
    ohne_nummern: &dyn Fn(&str) -> bool,
    verweise: bool,
) {
    let Some(symbol) = projekt.symbole.get(&teil.symbol) else {
        return;
    };
    let pos = teil.lage.position;
    let mut rechts = pos.x + Laenge::mm(3);
    if symbol.grafik.is_empty() {
        // Ersatz-Kasten mit Strichen zu den Pins
        for pin in &symbol.pins {
            let p = teil.lage.anwenden(pin.position);
            e.push(linie(vec![mm(pos), mm(p)], STRICH, TINTE));
            e.push(scheibe(mm(p), 0.6, TINTE));
        }
        let r = crate::Rechteck {
            min: pos - Punkt::mm(3, 3),
            max: pos + Punkt::mm(3, 3),
        };
        e.push(super::rechteck(r, STRICH, Some((255, 255, 255))));
    } else {
        for form in &symbol.grafik {
            let form = form.platzieren(&teil.lage);
            rechts = rechts.max(form.grenzen().1.x);
            form_element(e, &form);
        }
        if symbol.art != SymbolArt::Klemme && !ohne_nummern(&teil.symbol) {
            for pin in &symbol.pins {
                let innen = if pin.position.y.0 < 0 { 1.75 } else { -1.75 };
                if pin.name_zeigen && !pin.name.is_empty() {
                    let q = pin.position + Punkt::mm_f(0.75, innen);
                    let q = mm(teil.lage.anwenden(q));
                    e.extend(text(q, &pin.name, 1.8, TINTE, W::Links, S::Mitte));
                }
                if !pin.nummer_aus {
                    let q = pin.position + Punkt::mm_f(-0.75, innen);
                    let q = mm(teil.lage.anwenden(q));
                    e.extend(text(
                        q,
                        teil.pin_nummer(pin),
                        1.8,
                        TINTE,
                        W::Rechts,
                        S::Mitte,
                    ));
                }
            }
        }
    }
    let x = rechts.als_mm() + 1.5;
    let y = pos.y.als_mm();
    if symbol.art == SymbolArt::Klemme {
        // Klemme: rechts die Nummer, links einmal die Leiste ("-X1  1 2 3")
        let (leiste, nummer) = teil
            .kennzeichen
            .rsplit_once(':')
            .unwrap_or((teil.kennzeichen.as_str(), ""));
        e.extend(text((x, y), nummer, 2.0, TINTE, W::Links, S::Mitte));
        if anfang.ist_anfang(leiste, pos) {
            let p = (pos.x.als_mm() - 2.5, y);
            e.extend(text(p, leiste, 2.5, TINTE, W::Rechts, S::Mitte));
        }
    } else {
        e.extend(text(
            (x, y),
            &teil.kennzeichen,
            2.5,
            TINTE,
            W::Links,
            S::Mitte,
        ));
    }
    // Unter dem Kennzeichen: Stromkreis, Kontaktspiegel (Spule) oder Querverweis (Kontakt)
    let unter = |zeile: usize| (x, y + 2.0 + 3.0 * zeile as f64);
    if let Some(k) = &teil.stromkreis {
        let p = unter(0);
        e.extend(text(
            (p.0, p.1 + 0.75),
            k,
            2.0,
            (30, 90, 200),
            W::Links,
            S::Mitte,
        ));
    }
    if !verweise {
        return;
    }
    match symbol.art {
        SymbolArt::Spule => {
            for (i, k) in geraete.kontaktspiegel(teil.id).iter().enumerate() {
                let art = if k.art == SymbolArt::Oeffner {
                    "Ö"
                } else {
                    "S"
                };
                let zeile = format!("{art}  {}  {}", k.pins, k.verweis);
                e.extend(text(unter(i), &zeile, 2.2, TINTE, W::Links, S::Oben));
            }
        }
        a if a.ist_kontakt() || a == SymbolArt::Unterbrechung => {
            let v = geraete.querverweis(teil.id);
            e.extend(text(unter(0), &v, 2.2, TINTE, W::Links, S::Oben));
        }
        _ => {}
    }
}

/// Eine Grundform des Symbols (schon platziert) als Element.
fn form_element(e: &mut Vec<Element>, form: &Form) {
    let weiss = Some((255, 255, 255));
    match form {
        Form::Linie { punkte } => e.push(linie(
            punkte.iter().map(|p| mm(*p)).collect(),
            STRICH,
            TINTE,
        )),
        Form::Rechteck { a, b } => {
            let r = crate::Rechteck {
                min: Punkt::neu(a.x.min(b.x), a.y.min(b.y)),
                max: Punkt::neu(a.x.max(b.x), a.y.max(b.y)),
            };
            e.push(super::rechteck(r, STRICH, weiss));
        }
        Form::Kreis { mitte, radius } => e.push(Element::Kreis {
            mitte: mm(*mitte),
            radius: radius.als_mm(),
            breite: STRICH,
            farbe: Some(TINTE),
            fuellung: weiss,
        }),
        Form::Text {
            position,
            text: t,
            hoehe,
        } => {
            e.extend(text(
                mm(*position),
                t,
                hoehe.als_mm(),
                TINTE,
                W::Mitte,
                S::Mitte,
            ));
        }
        Form::Bogen { .. } => e.push(linie(
            form.umriss().iter().map(|p| mm(*p)).collect(),
            STRICH,
            TINTE,
        )),
        Form::Flaeche { punkte } => e.push(Element::Linie {
            punkte: punkte.iter().map(|p| mm(*p)).collect(),
            breite: STRICH,
            farbe: TINTE,
            geschlossen: true,
            fuellung: Some(TINTE),
        }),
        Form::Scheibe { mitte, radius } => e.push(scheibe(mm(*mitte), radius.als_mm(), TINTE)),
    }
}

fn linie(punkte: Vec<(f64, f64)>, breite: f64, farbe: Rgb) -> Element {
    Element::Linie {
        punkte,
        breite,
        farbe,
        geschlossen: false,
        fuellung: None,
    }
}

fn scheibe(mitte: (f64, f64), radius: f64, farbe: Rgb) -> Element {
    Element::Kreis {
        mitte,
        radius,
        breite: 0.0,
        farbe: None,
        fuellung: Some(farbe),
    }
}
