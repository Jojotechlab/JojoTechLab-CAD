//! Formblatt als Zeichenelemente: Variablen ersetzt, Bilder eingepasst.

use std::collections::BTreeMap;

use super::{Element, Kontext, Senkrecht, Waagerecht, mm, rechteck_farbig, text};
use crate::formblatt::{Ausrichtung, Bild, FormElement, Formblatt};
use crate::grafik::Form;
use crate::variablen::ersetzen;
use crate::{Punkt, Rechteck};

/// Alle Elemente eines Formblatts.
pub fn formblatt_elemente(
    f: &Formblatt,
    kontext: &Kontext,
    variablen: &BTreeMap<String, String>,
) -> Vec<Element> {
    f.elemente
        .iter()
        .flat_map(|e| element(e, &f.bilder, kontext, variablen))
        .collect()
}

/// Ein Element zeichnen. `None` = nichts zu sehen (leerer Text, Bild fehlt).
pub fn element(
    e: &FormElement,
    bilder: &BTreeMap<String, Bild>,
    kontext: &Kontext,
    variablen: &BTreeMap<String, String>,
) -> Option<Element> {
    let breite = e.breite.als_mm();
    let linie = |punkte: Vec<Punkt>, geschlossen, fuellung| Element::Linie {
        punkte: punkte.into_iter().map(mm).collect(),
        breite,
        farbe: e.farbe,
        geschlossen,
        fuellung,
    };
    Some(match &e.form {
        Form::Rechteck { a, b } => {
            let r = Rechteck {
                min: Punkt::neu(a.x.min(b.x), a.y.min(b.y)),
                max: Punkt::neu(a.x.max(b.x), a.y.max(b.y)),
            };
            match &e.bild {
                Some(name) => bild_einpassen(r, bilder.get(name)?),
                None => rechteck_farbig(r, breite, e.farbe, e.fuellung),
            }
        }
        Form::Kreis { mitte, radius } => Element::Kreis {
            mitte: mm(*mitte),
            radius: radius.als_mm(),
            breite,
            farbe: Some(e.farbe),
            fuellung: e.fuellung,
        },
        Form::Scheibe { mitte, radius } => Element::Kreis {
            mitte: mm(*mitte),
            radius: radius.als_mm(),
            breite: 0.0,
            farbe: None,
            fuellung: Some(e.farbe),
        },
        Form::Text {
            position,
            text: t,
            hoehe,
        } => {
            return text(
                mm(*position),
                &ersetzen(t, kontext, variablen),
                hoehe.als_mm(),
                e.farbe,
                match e.ausrichtung {
                    Ausrichtung::Links => Waagerecht::Links,
                    Ausrichtung::Mitte => Waagerecht::Mitte,
                    Ausrichtung::Rechts => Waagerecht::Rechts,
                },
                Senkrecht::Mitte,
            );
        }
        Form::Flaeche { punkte } => linie(punkte.clone(), true, Some(e.farbe)),
        Form::Linie { .. } | Form::Bogen { .. } => linie(e.form.umriss(), false, None),
    })
}

/// Bild mittig in den Platz legen, Seitenverhältnis bleibt.
fn bild_einpassen(platz: Rechteck, bild: &Bild) -> Element {
    let ((x0, y0), (x1, y1)) = (mm(platz.min), mm(platz.max));
    let (b, h) = (bild.breite.max(1) as f64, bild.hoehe.max(1) as f64);
    let massstab = ((x1 - x0) / b).min((y1 - y0) / h);
    let (b, h) = (b * massstab, h * massstab);
    Element::Bild {
        position: ((x0 + x1 - b) / 2.0, (y0 + y1 - h) / 2.0),
        breite: b,
        hoehe: h,
        png: bild.png.clone(),
    }
}
