//! Fertigungsdaten (Etappe P6): Gerber pro Lage, Bohrdatei, Stückliste, Bestückung.
//!
//! Dateinamen mit den üblichen Endungen (.gtl, .gbl, .gts …), die
//! Platinen-Hersteller automatisch erkennen.
//!
//! Texte im Bestückungsdruck: eigene Strichschrift (`ecad_core::strichschrift`),
//! Kennzeichen (z. B. „-R1“) über jedem Bauteil.
//!
//! Noch nicht dabei: Kupferflächen, Fräsungen.

use std::collections::BTreeMap;
use std::fmt::Write;

use ecad_core::grafik::{BOGEN_SCHRITTE, Form};
use ecad_core::strichschrift::text_striche;
use ecad_core::{Drehung, Kupferlage, Laenge, Lage, Platine, PlatinenTeil, Projekt, Punkt};

use crate::gerber::{Blende, Gerber};

/// Linienbreite für Bestückungsdruck und Umriss.
const DRUCK_BREITE: i64 = 150_000;
const UMRISS_BREITE: i64 = 100_000;
/// Abstand Kennzeichen (Textmitte) über dem Courtyard.
const KENNZEICHEN_ABSTAND: i64 = 900_000;
/// Lötstopp ist pro Seite so viel größer als das Pad.
const MASKE_RAND: i64 = 50_000;

/// Eine fertige Datei: Name und Inhalt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Datei {
    pub name: String,
    pub inhalt: String,
    /// Kurze Erklärung für die Liste in der App
    pub was: &'static str,
}

/// Pad auf der Platine: Mitte, Blende, Lagen, Bohrung (0 = SMD).
pub(crate) struct PadAufPlatine {
    pub mitte: Punkt,
    pub breite: i64,
    pub hoehe: i64,
    pub form: ecad_core::footprint::PadForm,
    pub lagen: Vec<Kupferlage>,
    pub bohrung: i64,
    pub netz: String,
}

pub(crate) fn pads(platine: &Platine) -> Vec<PadAufPlatine> {
    let alle = Kupferlage::alle(platine.lagen);
    let mut liste = Vec::new();
    for t in &platine.teile {
        let Some(fp) = platine.footprint_von(t) else {
            continue;
        };
        for pad in &fp.pads {
            let (a, b) = pad.grenzen();
            let (a, b) = (t.lage.anwenden(a), t.lage.anwenden(b));
            let lagen = if !pad.art.ist_smd() {
                alle.clone()
            } else if t.unten {
                vec![Kupferlage::Unten]
            } else {
                vec![Kupferlage::Oben]
            };
            liste.push(PadAufPlatine {
                mitte: t.lage.anwenden(pad.position),
                breite: (b.x.0 - a.x.0).abs(),
                hoehe: (b.y.0 - a.y.0).abs(),
                form: pad.form,
                lagen,
                bohrung: pad.art.bohrung().0,
                netz: t.netze.get(&pad.nummer).cloned().unwrap_or_default(),
            });
        }
    }
    liste
}

/// Blende für ein Pad, `plus` = Vergrößerung pro Seite (Lötstopp).
pub(crate) fn blende(p: &PadAufPlatine, plus: i64) -> Blende {
    use ecad_core::footprint::PadForm::*;
    let (b, h) = (p.breite + 2 * plus, p.hoehe + 2 * plus);
    match p.form {
        Rund => Blende::Kreis(b),
        Oval => Blende::Oval(b, h),
        // Abgerundete Ecken: als Rechteck (etwas mehr Kupfer, unkritisch)
        Rechteck | Abgerundet => Blende::Rechteck(b, h),
    }
}

/// Kupferlage als Gerber.
fn kupfer(platine: &Platine, lage: Kupferlage, nr: usize) -> String {
    let seite = match lage {
        Kupferlage::Oben => "Top",
        Kupferlage::Unten => "Bot",
        _ => "Inr",
    };
    let mut g = Gerber::neu(&format!("Copper,L{nr},{seite}"), true);
    // Erst Flächen mit Aussparungen, dann das Kupfer darüber
    crate::flaechen::flaechen_gerber(&mut g, platine, lage);
    for p in pads(platine).iter().filter(|p| p.lagen.contains(&lage)) {
        g.stempeln(blende(p, 0), p.mitte);
    }
    for b in platine.bahnen.iter().filter(|b| b.lage == lage) {
        g.linie(b.breite.0, &b.punkte);
    }
    for v in &platine.vias {
        g.stempeln(Blende::Kreis(v.durchmesser.0), v.position);
    }
    g.fertig()
}

/// Lötstopp (`paste` = false) oder Lotpaste (`paste` = true) einer Seite.
fn maske(platine: &Platine, unten: bool, paste: bool) -> String {
    let seite = if unten { "Bot" } else { "Top" };
    let art = if paste { "Paste" } else { "Soldermask" };
    // Lötstopp-Datei zeigt die Öffnungen (negativ gemeint)
    let mut g = Gerber::neu(&format!("{art},{seite}"), paste);
    let lage = if unten {
        Kupferlage::Unten
    } else {
        Kupferlage::Oben
    };
    for p in pads(platine).iter().filter(|p| p.lagen.contains(&lage)) {
        if paste && p.bohrung > 0 {
            continue;
        }
        let plus = if paste { 0 } else { MASKE_RAND };
        g.stempeln(blende(p, plus), p.mitte);
    }
    g.fertig()
}

/// Punkte eines Kreisbogens (Bildschirm: gegen den Uhrzeigersinn).
pub(crate) fn bogen_punkte(mitte: Punkt, start: Punkt, ende: Punkt) -> Vec<Punkt> {
    let (mx, my) = (mitte.x.als_mm(), mitte.y.als_mm());
    let r = ((start.x.als_mm() - mx).powi(2) + (start.y.als_mm() - my).powi(2)).sqrt();
    let w0 = (my - start.y.als_mm()).atan2(start.x.als_mm() - mx);
    let mut w1 = (my - ende.y.als_mm()).atan2(ende.x.als_mm() - mx);
    if w1 <= w0 {
        w1 += std::f64::consts::TAU;
    }
    let n = ((w1 - w0) / std::f64::consts::TAU * BOGEN_SCHRITTE as f64)
        .ceil()
        .max(2.0) as usize;
    (0..=n)
        .map(|i| {
            let w = w0 + (w1 - w0) * i as f64 / n as f64;
            Punkt::mm_f(mx + r * w.cos(), my - r * w.sin())
        })
        .collect()
}

/// Eine Druck-Form eines Teils (Texte noch nicht).
fn druck_form(g: &mut Gerber, f: &Form, lage: &Lage) {
    let t = |p: &Punkt| lage.anwenden(*p);
    match f {
        Form::Linie { punkte } => g.linie(DRUCK_BREITE, &punkte.iter().map(t).collect::<Vec<_>>()),
        Form::Rechteck { a, b } => {
            let e = [*a, Punkt::neu(b.x, a.y), *b, Punkt::neu(a.x, b.y), *a];
            g.linie(DRUCK_BREITE, &e.iter().map(t).collect::<Vec<_>>());
        }
        Form::Kreis { mitte, radius } => {
            let s = Punkt::neu(mitte.x + *radius, mitte.y);
            let mut p = bogen_punkte(*mitte, s, s);
            p.push(p[0]);
            g.linie(DRUCK_BREITE, &p.iter().map(t).collect::<Vec<_>>());
        }
        Form::Bogen { mitte, start, ende } => {
            g.linie(
                DRUCK_BREITE,
                &bogen_punkte(*mitte, *start, *ende)
                    .iter()
                    .map(t)
                    .collect::<Vec<_>>(),
            );
        }
        Form::Flaeche { punkte } => g.flaeche(&punkte.iter().map(t).collect::<Vec<_>>()),
        Form::Scheibe { mitte, radius } => g.stempeln(Blende::Kreis(radius.0 * 2), t(mitte)),
        Form::Text {
            position,
            text,
            hoehe,
        } => {
            for zug in text_striche(text, *position, *hoehe) {
                g.linie(DRUCK_BREITE, &zug.iter().map(t).collect::<Vec<_>>());
            }
        }
    }
}

/// Bestückungsdruck einer Seite.
fn druck(platine: &Platine, unten: bool) -> String {
    let seite = if unten { "Bot" } else { "Top" };
    let mut g = Gerber::neu(&format!("Legend,{seite}"), true);
    for t in platine.teile.iter().filter(|t| t.unten == unten) {
        if let Some(fp) = platine.footprint_von(t) {
            for f in &fp.druck {
                druck_form(&mut g, f, &t.lage);
            }
            // Kennzeichen über dem Bauteil (1 mm hoch)
            let (a, b) = fp.courtyard;
            let position = Punkt::neu(
                Laenge((a.x.0 + b.x.0) / 2),
                Laenge(a.y.0.min(b.y.0) - KENNZEICHEN_ABSTAND),
            );
            let text = Form::Text {
                position,
                text: t.kennzeichen.clone(),
                hoehe: Laenge::mm(1),
            };
            druck_form(&mut g, &text, &t.lage);
        }
    }
    g.fertig()
}

/// Platinen-Umriss.
fn umriss(platine: &Platine) -> String {
    let (a, b) = platine.umriss;
    let mut g = Gerber::neu("Profile,NP", true);
    let e = [a, Punkt::neu(b.x, a.y), b, Punkt::neu(a.x, b.y), a];
    g.linie(UMRISS_BREITE, &e);
    g.fertig()
}

/// Bohrdatei (Excellon), alle Bohrungen durchkontaktiert, mm mit Dezimalpunkt.
fn bohrungen(platine: &Platine) -> String {
    let mut werkzeuge: BTreeMap<i64, Vec<Punkt>> = BTreeMap::new();
    for p in pads(platine).into_iter().filter(|p| p.bohrung > 0) {
        werkzeuge.entry(p.bohrung).or_default().push(p.mitte);
    }
    for v in &platine.vias {
        werkzeuge.entry(v.bohrung.0).or_default().push(v.position);
    }
    let mut t = String::from("M48\n; JojoTechLab CAD Bohrdatei, durchkontaktiert (PTH)\nMETRIC\n");
    for (i, d) in werkzeuge.keys().enumerate() {
        let _ = writeln!(t, "T{}C{:.3}", i + 1, *d as f64 / 1e6);
    }
    t.push_str("%\n");
    for (i, orte) in werkzeuge.values().enumerate() {
        let _ = writeln!(t, "T{}", i + 1);
        for p in orte {
            let _ = writeln!(t, "X{:.4}Y{:.4}", p.x.als_mm(), -p.y.als_mm());
        }
    }
    t.push_str("M30\n");
    t
}

fn grad(d: Drehung) -> u32 {
    match d {
        Drehung::Grad0 => 0,
        Drehung::Grad90 => 90,
        Drehung::Grad180 => 180,
        Drehung::Grad270 => 270,
    }
}

/// Bestückungsliste (Pick & Place): Mitte, Seite, Drehung. Y nach oben wie Gerber.
fn bestueckung(platine: &Platine) -> String {
    let zeilen: Vec<Vec<String>> = platine
        .teile
        .iter()
        .map(|t: &PlatinenTeil| {
            vec![
                t.kennzeichen.clone(),
                t.footprint.clone(),
                if t.unten { "unten" } else { "oben" }.into(),
                format!("{:.3}", t.lage.position.x.als_mm()).replace('.', ","),
                format!("{:.3}", -t.lage.position.y.als_mm()).replace('.', ","),
                grad(t.lage.drehung).to_string(),
            ]
        })
        .collect();
    let kopf = [
        "Kennzeichen",
        "Footprint",
        "Seite",
        "X mm",
        "Y mm",
        "Drehung",
    ];
    ecad_core::stueckliste::csv(&kopf, &zeilen)
}

/// Stückliste nur für die Teile auf der Platine, mit Footprint.
fn stueckliste(projekt: &Projekt, platine: &Platine) -> String {
    let fp: BTreeMap<&str, &str> = platine
        .teile
        .iter()
        .map(|t| (t.kennzeichen.as_str(), t.footprint.as_str()))
        .collect();
    let mut zeilen = Vec::new();
    for p in ecad_core::stueckliste::stueckliste(projekt) {
        let k: Vec<&String> = p
            .kennzeichen
            .iter()
            .filter(|k| fp.contains_key(k.as_str()))
            .collect();
        if k.is_empty() {
            continue;
        }
        let mut fps: Vec<&str> = k.iter().map(|x| fp[x.as_str()]).collect();
        fps.dedup();
        let a = p.artikel.clone().unwrap_or_default();
        zeilen.push(vec![
            (zeilen.len() + 1).to_string(),
            k.len().to_string(),
            p.bezeichnung(),
            a.hersteller,
            a.artikelnummer,
            fps.join(", "),
            k.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", "),
        ]);
    }
    let kopf = [
        "Pos",
        "Menge",
        "Bezeichnung",
        "Hersteller",
        "Artikelnummer",
        "Footprint",
        "Kennzeichen",
    ];
    ecad_core::stueckliste::csv(&kopf, &zeilen)
}

/// Endung der Kupferlage (Protel-Endungen, kennt jeder Hersteller).
fn kupfer_name(lage: Kupferlage) -> (&'static str, &'static str) {
    match lage {
        Kupferlage::Oben => ("Kupfer-Oben", "gtl"),
        Kupferlage::Innen1 => ("Kupfer-Innen1", "g2"),
        Kupferlage::Innen2 => ("Kupfer-Innen2", "g3"),
        Kupferlage::Unten => ("Kupfer-Unten", "gbl"),
    }
}

/// Alle Fertigungsdateien. `name` = Anfang der Dateinamen (z. B. Projektname).
pub fn fertigungsdaten(projekt: &Projekt, name: &str) -> Vec<Datei> {
    let Some(p) = &projekt.platine else {
        return Vec::new();
    };
    let datei = |teil: &str, endung: &str, inhalt: String, was| Datei {
        name: format!("{name}-{teil}.{endung}"),
        inhalt,
        was,
    };
    let mut liste = Vec::new();
    for (i, l) in Kupferlage::alle(p.lagen).into_iter().enumerate() {
        let (teil, endung) = kupfer_name(l);
        liste.push(datei(teil, endung, kupfer(p, l, i + 1), "Kupfer"));
    }
    liste.push(datei(
        "Loetstopp-Oben",
        "gts",
        maske(p, false, false),
        "Lötstopplack oben",
    ));
    liste.push(datei(
        "Loetstopp-Unten",
        "gbs",
        maske(p, true, false),
        "Lötstopplack unten",
    ));
    liste.push(datei(
        "Paste-Oben",
        "gtp",
        maske(p, false, true),
        "Lotpaste oben (SMD)",
    ));
    liste.push(datei(
        "Paste-Unten",
        "gbp",
        maske(p, true, true),
        "Lotpaste unten (SMD)",
    ));
    liste.push(datei(
        "Druck-Oben",
        "gto",
        druck(p, false),
        "Bestückungsdruck oben",
    ));
    liste.push(datei(
        "Druck-Unten",
        "gbo",
        druck(p, true),
        "Bestückungsdruck unten",
    ));
    liste.push(datei("Umriss", "gm1", umriss(p), "Platinen-Umriss"));
    liste.push(datei(
        "Bohrungen",
        "drl",
        bohrungen(p),
        "Bohrdatei (Excellon)",
    ));
    liste.push(datei(
        "Stueckliste",
        "csv",
        stueckliste(projekt, p),
        "Stückliste",
    ));
    liste.push(datei(
        "Bestueckung",
        "csv",
        bestueckung(p),
        "Bestückungsliste",
    ));
    liste
}

/// Dateien in einen Ordner schreiben.
pub fn schreiben(dateien: &[Datei], ordner: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(ordner)?;
    for d in dateien {
        std::fs::write(ordner.join(&d.name), &d.inhalt)?;
    }
    Ok(())
}
