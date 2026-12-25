//! Gezeichnetes Formblatt an ein anderes Papier oder andere Spalten anpassen.
//!
//! - Randleisten und Rahmen, die noch wie erzeugt sind: neu erzeugen.
//! - Alles im Schriftfeld (auch Logo): mit der Ecke unten rechts mitnehmen.
//! - Selbst Gezeichnetes bleibt liegen. Ragt es über das Papier, geht es auch mit.

use super::{Beschriftung, FormElement, Formblatt, erzeugen};
use crate::{Blattformat, Form, Laenge, Punkt, Rechteck, Schriftfeld};

/// Kein Teil des Rahmens.
const NICHTS: Beschriftung = Beschriftung {
    oben: false,
    unten: false,
    links: false,
    rechts: false,
    schriftfeld: false,
};

/// Zeichnung vom Format `alt` auf das Format `neu` umstellen.
pub fn anpassen(f: &mut Formblatt, alt: &Blattformat, neu: &Blattformat) {
    if alt == neu {
        return;
    }
    // Welche Randleisten sind noch da? Ohne Leiste gibt es nur die 2 Rahmen-Linien.
    let leiste = |b: Beschriftung| {
        let teile = erzeugen(alt, b).elemente;
        teile[2..].iter().any(|e| f.elemente.contains(e))
    };
    let b = Beschriftung {
        oben: leiste(Beschriftung {
            oben: true,
            ..NICHTS
        }),
        unten: leiste(Beschriftung {
            unten: true,
            ..NICHTS
        }),
        links: leiste(Beschriftung {
            links: true,
            ..NICHTS
        }),
        rechts: leiste(Beschriftung {
            rechts: true,
            ..NICHTS
        }),
        schriftfeld: false,
    };
    let rahmen_alt = erzeugen(alt, b).elemente;
    let hat_rahmen = rahmen_alt.iter().any(|e| f.elemente.contains(e));

    let feld = Schriftfeld::bereich(alt);
    let weg = neu.zeichenbereich().max - alt.zeichenbereich().max;
    let papier = neu.papier();
    let mut rest = Vec::new();
    for mut e in std::mem::take(&mut f.elemente) {
        if rahmen_alt.contains(&e) {
            continue;
        }
        if liegt_in(&e, &feld) {
            schieben(&mut e.form, weg);
        } else {
            // Nur in der Richtung schieben, in der es über das Papier ragt
            let (_, ende) = grenzen(&e);
            let raus = |ende, rand, weg| if ende > rand { weg } else { Laenge(0) };
            let x = raus(ende.x, papier.max.x, weg.x);
            let y = raus(ende.y, papier.max.y, weg.y);
            schieben(&mut e.form, Punkt::neu(x, y));
        }
        rest.push(e);
    }
    if hat_rahmen {
        f.elemente = erzeugen(neu, b).elemente;
    }
    f.elemente.extend(rest);
}

/// Grenzen eines Elements. Bei Text zählt nur der Bezugspunkt.
fn grenzen(e: &FormElement) -> (Punkt, Punkt) {
    match &e.form {
        Form::Text { position, .. } => (*position, *position),
        form => form.grenzen(),
    }
}

/// Liegt das Element ganz im Bereich?
fn liegt_in(e: &FormElement, r: &Rechteck) -> bool {
    let (a, b) = grenzen(e);
    r.enthaelt(a) && r.enthaelt(b)
}

fn schieben(form: &mut Form, weg: Punkt) {
    let punkte: Vec<&mut Punkt> = match form {
        Form::Linie { punkte } | Form::Flaeche { punkte } => punkte.iter_mut().collect(),
        Form::Rechteck { a, b } => vec![a, b],
        Form::Kreis { mitte, .. } | Form::Scheibe { mitte, .. } => vec![mitte],
        Form::Text { position, .. } => vec![position],
        Form::Bogen { mitte, start, ende } => vec![mitte, start, ende],
    };
    for p in punkte {
        *p = *p + weg;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Papier;
    use crate::formblatt::Ausrichtung;

    #[test]
    fn a3_wird_a4_und_zurueck() {
        let a3 = Blattformat::a3_quer();
        let a4 = Blattformat::a4_quer();
        let alles = Beschriftung::default();
        let mut f = erzeugen(&a3, alles);
        anpassen(&mut f, &a3, &a4);
        assert_eq!(f, erzeugen(&a4, alles));
        // Hochformat und andere Spalten
        let hoch = Blattformat::neu(Papier::A4, false, 5, 9).unwrap();
        anpassen(&mut f, &a4, &hoch);
        assert_eq!(f, erzeugen(&hoch, alles));
        anpassen(&mut f, &hoch, &a3);
        assert_eq!(f, erzeugen(&a3, alles));
    }

    /// Früher falsch gespeichert: Papier A4, Zeichnung noch in A3-Größe.
    /// Rettung: Papier auf A3 und wieder auf A4 stellen.
    #[test]
    fn falsche_zeichnung_retten() {
        let a3 = Blattformat::a3_quer();
        let a4 = Blattformat::neu(Papier::A4, true, a3.spalten, a3.zeilen).unwrap();
        let mut f = erzeugen(&a3, Beschriftung::default());
        anpassen(&mut f, &a4, &a3);
        anpassen(&mut f, &a3, &a4);
        assert_eq!(f, erzeugen(&a4, Beschriftung::default()));
    }

    #[test]
    fn eigenes_bleibt_und_geloeschtes_kommt_nicht_wieder() {
        let (a3, a4) = (Blattformat::a3_quer(), Blattformat::a4_quer());
        let mut f = erzeugen(&a3, Beschriftung::default());
        // Überschrift "Firma" gelöscht, Logo-Kasten hinein, Texte ins Blatt
        f.elemente
            .retain(|e| !matches!(&e.form, Form::Text { text, .. } if text == "Firma"));
        let ecke = Schriftfeld::bereich(&a3).min;
        let logo = Form::Rechteck {
            a: ecke + Punkt::mm(2, 2),
            b: ecke + Punkt::mm(42, 22),
        };
        f.elemente.push(FormElement::neu(logo));
        for x in [50, 400] {
            let p = Punkt::mm(x, 60);
            let text = FormElement::text(p, "Notiz", 2.8, Ausrichtung::Links);
            f.elemente.push(text);
        }
        anpassen(&mut f, &a3, &a4);
        let ecke = Schriftfeld::bereich(&a4).min;
        let (n, papier) = (f.elemente.len(), a4.papier());
        let logo = f.elemente[n - 3].form.grenzen();
        assert_eq!(logo, (ecke + Punkt::mm(2, 2), ecke + Punkt::mm(42, 22)));
        let notiz = |x| FormElement::text(Punkt::mm(x, 60), "Notiz", 2.8, Ausrichtung::Links);
        assert_eq!(f.elemente[n - 2], notiz(50), "bleibt liegen");
        assert!(f.elemente.iter().all(|e| liegt_in(e, &papier)));
        let firma = f
            .elemente
            .iter()
            .any(|e| matches!(&e.form, Form::Text { text, .. } if text == "Firma"));
        assert!(!firma);
        // Leeres Formblatt bleibt leer
        let mut leer = Formblatt::default();
        anpassen(&mut leer, &a3, &a4);
        assert!(leer.elemente.is_empty());
    }
}
