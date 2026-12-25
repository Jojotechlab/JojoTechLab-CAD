//! Logik der Formblatt-Ebene: anklicken, schieben, ziehen, kopieren.
//! Ohne GUI, damit alles testbar bleibt. Auswahl = Nummern der Elemente.

use ecad_core::formblatt::{Ausrichtung, FormElement, Formblatt};
use ecad_core::{Form, Laenge, Punkt};

use crate::symbol_editor::{abstand, form_punkte, form_rahmen};

/// Rechteck aus zwei beliebigen Ecken: (links oben, rechts unten).
fn ordnen(a: Punkt, b: Punkt) -> (Punkt, Punkt) {
    (
        Punkt::neu(a.x.min(b.x), a.y.min(b.y)),
        Punkt::neu(a.x.max(b.x), a.y.max(b.y)),
    )
}

/// Rahmen um ein Element. `anzeige` macht aus dem Text das, was man sieht
/// (Variablen ersetzt). Die Textbreite ist geschätzt.
pub fn rahmen(e: &FormElement, anzeige: &dyn Fn(&str) -> String) -> (Punkt, Punkt) {
    let Form::Text {
        position: p,
        text,
        hoehe,
    } = &e.form
    else {
        return form_rahmen(&e.form);
    };
    // Schriftgröße = 1,25 × Texthöhe, ein Zeichen ist etwa halb so breit
    let groesse = hoehe.als_mm() * 1.25;
    let breite = Laenge::mm_f(anzeige(text).chars().count().max(1) as f64 * groesse * 0.52);
    let halb = Laenge::mm_f(groesse / 2.0);
    let links = match e.ausrichtung {
        Ausrichtung::Links => p.x,
        Ausrichtung::Mitte => p.x - Laenge(breite.0 / 2),
        Ausrichtung::Rechts => p.x - breite,
    };
    (
        Punkt::neu(links, p.y - halb),
        Punkt::neu(links + breite, p.y + halb),
    )
}

/// Element an der Stelle `p`. Flächen (Bild, Text) zählen innen mit,
/// Rechteck und Kreis nur am Rand, damit man an den Inhalt kommt.
/// Reihenfolge: Linien, dann Text, dann Bilder. Bei Gleichstand gewinnt oben.
pub fn element_bei(
    f: &Formblatt,
    p: Punkt,
    toleranz: Laenge,
    anzeige: &dyn Fn(&str) -> String,
) -> Option<usize> {
    let innen = |e: &FormElement| {
        let (a, b) = rahmen(e, anzeige);
        p.x >= a.x && p.x <= b.x && p.y >= a.y && p.y <= b.y
    };
    f.elemente
        .iter()
        .enumerate()
        .rev()
        .filter_map(|(i, e)| {
            let tol = toleranz.0 as f64;
            let wert = if e.bild.is_some() {
                innen(e).then_some((2, 0.0))
            } else if matches!(e.form, Form::Text { .. }) {
                innen(e).then_some((1, 0.0))
            } else {
                Some(abstand(&e.form, p))
                    .filter(|d| *d <= tol)
                    .map(|d| (0, d))
            };
            wert.map(|w| (i, w))
        })
        .min_by(|a, b| a.1.0.cmp(&b.1.0).then(a.1.1.total_cmp(&b.1.1)))
        .map(|(i, _)| i)
}

/// Elemente, die ganz im Rechteck a–b liegen (Auswahl-Rahmen).
pub fn im_rechteck(
    f: &Formblatt,
    a: Punkt,
    b: Punkt,
    anzeige: &dyn Fn(&str) -> String,
) -> Vec<usize> {
    let (min, max) = ordnen(a, b);
    f.elemente
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            let (x, y) = rahmen(e, anzeige);
            x.x >= min.x && x.y >= min.y && y.x <= max.x && y.y <= max.y
        })
        .map(|(i, _)| i)
        .collect()
}

/// Gewählte Elemente verschieben.
pub fn verschieben(f: &mut Formblatt, auswahl: &[usize], delta: Punkt) {
    for i in auswahl {
        if let Some(e) = f.elemente.get_mut(*i) {
            for p in form_punkte(&mut e.form) {
                *p = *p + delta;
            }
        }
    }
}

/// Gewählte Elemente löschen, unbenutzte Bilder auch.
pub fn loeschen(f: &mut Formblatt, auswahl: &[usize]) {
    let mut i = 0;
    f.elemente.retain(|_| {
        i += 1;
        !auswahl.contains(&(i - 1))
    });
    f.aufraeumen();
}

/// Kopie der gewählten Elemente mit ihren Bildern (Zwischenablage).
pub fn kopieren(f: &Formblatt, auswahl: &[usize]) -> Formblatt {
    let mut k = Formblatt {
        elemente: auswahl
            .iter()
            .filter_map(|i| f.elemente.get(*i).cloned())
            .collect(),
        bilder: f.bilder.clone(),
    };
    k.aufraeumen();
    k
}

/// Ablage versetzt einfügen. Gibt die neuen Nummern zurück (für die Auswahl).
pub fn einfuegen(f: &mut Formblatt, ablage: &Formblatt, delta: Punkt) -> Vec<usize> {
    let erste = f.elemente.len();
    for e in &ablage.elemente {
        let mut e = e.clone();
        if let Some(bild) = e.bild.as_ref().and_then(|n| ablage.bilder.get(n)) {
            e.bild = Some(f.bild_aufnehmen(e.bild.as_deref().unwrap_or(""), bild.clone()));
        }
        f.elemente.push(e);
    }
    let neu: Vec<usize> = (erste..f.elemente.len()).collect();
    verschieben(f, &neu, delta);
    neu
}

/// Reihenfolge ändern: nach vorn (über alles) oder nach hinten.
/// Gibt die neuen Nummern der Auswahl zurück.
pub fn reihenfolge(f: &mut Formblatt, auswahl: &[usize], vorn: bool) -> Vec<usize> {
    let mut gewaehlt = Vec::new();
    let mut rest = Vec::new();
    for (i, e) in f.elemente.drain(..).enumerate() {
        if auswahl.contains(&i) {
            gewaehlt.push(e);
        } else {
            rest.push(e);
        }
    }
    let (n, m) = (gewaehlt.len(), rest.len());
    if vorn {
        rest.extend(gewaehlt);
        f.elemente = rest;
        (m..m + n).collect()
    } else {
        gewaehlt.extend(rest);
        f.elemente = gewaehlt;
        (0..n).collect()
    }
}

/// Anfass-Punkte zum Ändern der Größe.
pub fn griffe(form: &Form) -> Vec<Punkt> {
    match form {
        Form::Linie { punkte } | Form::Flaeche { punkte } => punkte.clone(),
        Form::Rechteck { a, b } => vec![*a, Punkt::neu(b.x, a.y), *b, Punkt::neu(a.x, b.y)],
        Form::Kreis { mitte, radius } | Form::Scheibe { mitte, radius } => {
            vec![Punkt::neu(mitte.x + *radius, mitte.y)]
        }
        Form::Bogen { start, ende, .. } => vec![*start, *ende],
        Form::Text { .. } => Vec::new(),
    }
}

/// Anfass-Punkt `nr` nach `p` ziehen. Eine Größe von null wird nicht erlaubt.
pub fn griff_ziehen(form: &mut Form, nr: usize, p: Punkt) {
    let mut neu = form.clone();
    match &mut neu {
        Form::Linie { punkte } | Form::Flaeche { punkte } => {
            if let Some(q) = punkte.get_mut(nr) {
                *q = p;
            }
        }
        // Ecken: 0 links oben, 1 rechts oben, 2 rechts unten, 3 links unten
        Form::Rechteck { a, b } => {
            *(if nr == 0 || nr == 3 {
                &mut a.x
            } else {
                &mut b.x
            }) = p.x;
            *(if nr < 2 { &mut a.y } else { &mut b.y }) = p.y;
        }
        Form::Kreis { mitte, radius } | Form::Scheibe { mitte, radius } => {
            *radius = entfernung(*mitte, p);
        }
        Form::Bogen { start, ende, .. } => *(if nr == 0 { start } else { ende }) = p,
        Form::Text { .. } => {}
    }
    if hat_groesse(&neu) {
        *form = neu;
    }
}

/// Kürzeste Wege von `p` zu den Linien der anderen Elemente, getrennt nach
/// x (senkrechte Linien) und y (waagerechte Linien). Nur Linien, die neben `p`
/// liegen und höchstens `weite` entfernt sind.
fn linien_wege(
    f: &Formblatt,
    ohne: &[usize],
    p: Punkt,
    weite: Laenge,
) -> (Option<Laenge>, Option<Laenge>) {
    let naeher = |alt: &mut Option<Laenge>, neu: Laenge| {
        if neu.0.abs() <= weite.0 && alt.is_none_or(|a| neu.0.abs() < a.0.abs()) {
            *alt = Some(neu);
        }
    };
    let neben = |w: Laenge, a: Laenge, b: Laenge| w >= a.min(b) - weite && w <= a.max(b) + weite;
    let (mut x, mut y) = (None, None);
    for (_, e) in f
        .elemente
        .iter()
        .enumerate()
        .filter(|(i, _)| !ohne.contains(i))
    {
        for s in e.form.umriss().windows(2) {
            let (a, b) = (s[0], s[1]);
            if a.x == b.x && neben(p.y, a.y, b.y) {
                naeher(&mut x, a.x - p.x);
            }
            if a.y == b.y && neben(p.x, a.x, b.x) {
                naeher(&mut y, a.y - p.y);
            }
        }
    }
    (x, y)
}

/// Punkt einrasten: an Linien der Nachbarn (außer `ohne`), sonst aufs Raster.
/// So treffen sich Felder genau, auch wenn sie nicht auf dem Raster liegen.
pub fn einrasten(f: &Formblatt, ohne: &[usize], p: Punkt, raster: Laenge, weite: Laenge) -> Punkt {
    let (x, y) = linien_wege(f, ohne, p, weite);
    Punkt::neu(
        x.map_or(p.x.auf_raster(raster), |d| p.x + d),
        y.map_or(p.y.auf_raster(raster), |d| p.y + d),
    )
}

/// Weg beim Verschieben: Ecken der Auswahl rasten an Linien der Nachbarn ein,
/// sonst geht es in Raster-Schritten. `f` = Stand vor dem Verschieben.
pub fn schiebe_weg(
    f: &Formblatt,
    auswahl: &[usize],
    weg: Punkt,
    raster: Laenge,
    weite: Laenge,
) -> Punkt {
    let ecken = auswahl
        .iter()
        .filter_map(|i| f.elemente.get(*i))
        .flat_map(|e| griffe(&e.form));
    let (mut x, mut y): (Option<Laenge>, Option<Laenge>) = (None, None);
    for ecke in ecken {
        let (dx, dy) = linien_wege(f, auswahl, ecke + weg, weite);
        x = x.into_iter().chain(dx).min_by_key(|d| d.0.abs());
        y = y.into_iter().chain(dy).min_by_key(|d| d.0.abs());
    }
    Punkt::neu(
        x.map_or(weg.x.auf_raster(raster), |d| weg.x + d),
        y.map_or(weg.y.auf_raster(raster), |d| weg.y + d),
    )
}

/// Abstand zweier Punkte.
pub fn entfernung(a: Punkt, b: Punkt) -> Laenge {
    let (dx, dy) = ((a.x.0 - b.x.0) as f64, (a.y.0 - b.y.0) as f64);
    Laenge(dx.hypot(dy).round() as i64)
}

/// Ist die Form sichtbar groß (kein Punkt)?
pub fn hat_groesse(form: &Form) -> bool {
    match form {
        Form::Linie { punkte } | Form::Flaeche { punkte } => {
            punkte.windows(2).any(|w| w[0] != w[1])
        }
        Form::Rechteck { a, b } => a.x != b.x && a.y != b.y,
        Form::Kreis { radius, .. } | Form::Scheibe { radius, .. } => radius.0 > 0,
        Form::Bogen { mitte, start, ende } => mitte != start && mitte != ende && start != ende,
        Form::Text { text, .. } => !text.trim().is_empty(),
    }
}

/// Nach dem Ziehen: Rechteck wieder als links-oben / rechts-unten speichern.
pub fn aufraeumen(form: &mut Form) {
    if let Form::Rechteck { a, b } = form {
        (*a, *b) = ordnen(*a, *b);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecad_core::formblatt::Bild;

    fn gleich(t: &str) -> String {
        t.to_string()
    }

    fn beispiel() -> Formblatt {
        let mut f = Formblatt::default();
        let bild = Bild {
            breite: 1,
            hoehe: 1,
            png: "x".into(),
        };
        let name = f.bild_aufnehmen("logo", bild);
        let kasten = Form::rechteck_mm((0.0, 0.0), (100.0, 50.0));
        f.elemente = vec![
            FormElement::neu(kasten),
            FormElement {
                bild: Some(name),
                ..FormElement::neu(Form::rechteck_mm((10.0, 10.0), (40.0, 40.0)))
            },
            FormElement::text(Punkt::mm(20, 20), "{firma}", 4.0, Ausrichtung::Links),
        ];
        f
    }

    #[test]
    fn klick_trifft_das_richtige() {
        let f = beispiel();
        let bei = |x, y| element_bei(&f, Punkt::mm_f(x, y), Laenge::mm(1), &gleich);
        assert_eq!(bei(0.5, 30.0), Some(0));
        assert_eq!(bei(80.0, 30.0), None, "innen im Kasten: nichts");
        assert_eq!(bei(12.0, 35.0), Some(1));
        assert_eq!(bei(25.0, 20.0), Some(2), "Text liegt vor dem Bild");
        let alle = im_rechteck(&f, Punkt::mm(45, 45), Punkt::mm(5, 5), &gleich);
        assert_eq!(alle, [1, 2]);
    }

    #[test]
    fn kopieren_schieben_loeschen() {
        let mut f = beispiel();
        let k = kopieren(&f, &[1]);
        let mut anderes = Formblatt::default();
        assert_eq!(einfuegen(&mut anderes, &k, Punkt::mm(5, 0)), [0]);
        assert_eq!(anderes.bilder.len(), 1);
        assert_eq!(rahmen(&anderes.elemente[0], &gleich).0, Punkt::mm(15, 10));
        assert_eq!(reihenfolge(&mut f, &[0], true), [2]);
        assert!(f.elemente[0].bild.is_some());
        loeschen(&mut f, &[0, 2]);
        assert_eq!(f.elemente.len(), 1);
        assert!(f.bilder.is_empty(), "Bild geht mit");
    }

    /// Fehler von Jojo: Ecke gezogen, danach blieb eine Lücke von 0,5 mm.
    #[test]
    fn felder_treffen_sich_wieder_bei_jedem_fang() {
        use ecad_core::formblatt::{Beschriftung, erzeugen};
        use ecad_core::{Blattformat, Schriftfeld};
        let format = Blattformat::a4_quer();
        let alt = erzeugen(&format, Beschriftung::default());
        let feld = Schriftfeld::zellen(&format)[3].bereich; // Dokumentenart
        let form = Form::Rechteck {
            a: feld.min,
            b: feld.max,
        };
        let nr = alt.elemente.iter().position(|e| e.form == form).unwrap();
        let weite = Laenge::mm(1);
        // Hand trifft nicht genau
        let daneben = Punkt::mm_f(0.3, -0.2);
        for raster in [0.5, 1.0, 2.5, 5.0].map(Laenge::mm_f) {
            let mut f = alt.clone();
            griff_ziehen(&mut f.elemente[nr].form, 0, feld.min + Punkt::mm(3, 3));
            let ziel = einrasten(&f, &[nr], feld.min + daneben, raster, weite);
            griff_ziehen(&mut f.elemente[nr].form, 0, ziel);
            assert_eq!(f, alt, "Ecke, Fang {raster:?}");

            verschieben(&mut f, &[nr], Punkt::mm(-20, -30));
            let weg = schiebe_weg(&f, &[nr], Punkt::mm(20, 30) + daneben, raster, weite);
            verschieben(&mut f, &[nr], weg);
            assert_eq!(f, alt, "Verschieben, Fang {raster:?}");
        }
        // Weit weg von Linien gilt das Raster
        let frei = einrasten(&alt, &[], Punkt::mm_f(100.2, 100.7), Laenge::mm(1), weite);
        assert_eq!(frei, Punkt::mm(100, 101));
    }

    #[test]
    fn griffe_aendern_die_groesse() {
        let mut r = Form::rechteck_mm((0.0, 0.0), (10.0, 10.0));
        griff_ziehen(&mut r, 1, Punkt::mm(20, -5));
        assert_eq!(
            r,
            Form::Rechteck {
                a: Punkt::mm(0, -5),
                b: Punkt::mm(20, 10)
            }
        );
        // Über die andere Ecke hinaus: erst beim Loslassen ordnen
        griff_ziehen(&mut r, 1, Punkt::mm(-10, -5));
        aufraeumen(&mut r);
        assert_eq!(
            r,
            Form::Rechteck {
                a: Punkt::mm(-10, -5),
                b: Punkt::mm(0, 10)
            }
        );
        // Auf null ziehen geht nicht
        let alt = r.clone();
        griff_ziehen(&mut r, 0, Punkt::mm(0, 0));
        assert_eq!(r, alt);
        let mut k = Form::Kreis {
            mitte: Punkt::mm(0, 0),
            radius: Laenge::mm(1),
        };
        griff_ziehen(&mut k, 0, Punkt::mm(3, 4));
        assert_eq!(griffe(&k), [Punkt::mm(5, 0)]);
    }
}
