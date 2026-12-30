//! Export als KiCad-Platine (.kicad_pcb, Format KiCad 7), eigene Umsetzung.
//!
//! Wofür: in KiCad weiterarbeiten oder in SolidCraft (3D) einlesen.
//!
//! Vereinfachung: Jeder Footprint steht mit Winkel 0 auf der Platine, die
//! Pads und Linien sind schon fertig gedreht/gespiegelt. Die Geometrie ist
//! exakt, nur der Drehwinkel des Bauteils steht nicht extra in der Datei.
//!
//! KiCad und JojoTechLab CAD: beide mm, Y nach unten → Koordinaten 1:1,
//! nur um 50 mm verschoben (sonst liegt die Platine links oben neben dem Blatt).

use std::collections::BTreeMap;
use std::fmt::Write;

use ecad_core::footprint::{PadArt, PadForm};
use ecad_core::grafik::Form;
use ecad_core::{Kupferlage, Lage, Platine, PlatinenTeil, Projekt, Punkt};

/// Zahl in mm ohne überflüssige Nullen.
fn z(nm: i64) -> String {
    let t = format!("{:.6}", nm as f64 / 1e6);
    let t = t.trim_end_matches('0').trim_end_matches('.');
    if t.is_empty() || t == "-" {
        "0".into()
    } else {
        t.into()
    }
}

fn xy(p: Punkt) -> String {
    format!("{} {}", z(p.x.0), z(p.y.0))
}

/// Verschiebung auf dem Blatt, damit die Platine in KiCad auf dem A4-Rahmen liegt.
const VERSATZ: i64 = 50_000_000;

/// Absolute Position auf dem KiCad-Blatt.
fn ab(p: Punkt) -> String {
    format!("{} {}", z(p.x.0 + VERSATZ), z(p.y.0 + VERSATZ))
}

/// Text in Anführungszeichen (\ und " geschützt).
fn q(t: &str) -> String {
    format!("\"{}\"", t.replace('\\', "\\\\").replace('"', "\\\""))
}

/// KiCad-Name einer Kupferlage.
pub fn lagen_name(l: Kupferlage) -> &'static str {
    match l {
        Kupferlage::Oben => "F.Cu",
        Kupferlage::Innen1 => "In1.Cu",
        Kupferlage::Innen2 => "In2.Cu",
        Kupferlage::Unten => "B.Cu",
    }
}

/// Lagen-Tabelle am Dateianfang.
fn lagen(platine: &Platine) -> String {
    let mut t = String::from("  (layers\n");
    for l in Kupferlage::alle(platine.lagen) {
        let nr = match l {
            Kupferlage::Oben => 0,
            Kupferlage::Innen1 => 1,
            Kupferlage::Innen2 => 2,
            Kupferlage::Unten => 31,
        };
        let _ = writeln!(t, "    ({nr} \"{}\" signal)", lagen_name(l));
    }
    let technik = [
        (34, "B.Paste"),
        (35, "F.Paste"),
        (36, "B.SilkS"),
        (37, "F.SilkS"),
        (38, "B.Mask"),
        (39, "F.Mask"),
        (44, "Edge.Cuts"),
        (46, "B.CrtYd"),
        (47, "F.CrtYd"),
        (48, "B.Fab"),
        (49, "F.Fab"),
    ];
    for (nr, n) in technik {
        let _ = writeln!(t, "    ({nr} \"{n}\" user)");
    }
    t.push_str("  )\n");
    t
}

/// Netz-Nummern: 0 = ohne Netz, dann alphabetisch.
fn netz_nummern(platine: &Platine) -> BTreeMap<String, usize> {
    let mut namen: Vec<String> = platine.netze().into_keys().collect();
    for n in platine
        .bahnen
        .iter()
        .map(|b| &b.netz)
        .chain(platine.vias.iter().map(|v| &v.netz))
        .chain(platine.flaechen.iter().map(|f| &f.netz))
    {
        if !n.is_empty() && !namen.contains(n) {
            namen.push(n.clone());
        }
    }
    namen.sort();
    namen
        .into_iter()
        .enumerate()
        .map(|(i, n)| (n, i + 1))
        .collect()
}

/// Nur die Nummer (für Bahnen und Vias, so will es KiCad).
fn netz_nr(nummern: &BTreeMap<String, usize>, name: &str) -> String {
    format!("(net {})", nummern.get(name).copied().unwrap_or(0))
}

/// Nummer und Name (für Pads).
fn netz(nummern: &BTreeMap<String, usize>, name: &str) -> String {
    match nummern.get(name) {
        Some(n) => format!("(net {n} {})", q(name)),
        None => "(net 0 \"\")".into(),
    }
}

/// Seite eines Teils: Präfix "F." oder "B.".
fn seite(t: &PlatinenTeil) -> &'static str {
    if t.unten { "B." } else { "F." }
}

/// Linie im Footprint (relativ zur Mitte).
fn fp_linie(t: &mut String, a: Punkt, b: Punkt, lage: &str, breite: &str) {
    let _ = writeln!(
        t,
        "    (fp_line (start {}) (end {}) (stroke (width {breite}) (type solid)) (layer \"{lage}\"))",
        xy(a),
        xy(b)
    );
}

/// Grafik eines Footprints (Druck oder Fab) schreiben, Punkte schon relativ und gedreht.
fn fp_formen(t: &mut String, formen: &[Form], lage: &Lage, ebene: &str) {
    let rel = |p: &Punkt| lage.anwenden(*p) - lage.position;
    let w = "0.15";
    for f in formen {
        match f {
            Form::Linie { punkte } => {
                for s in punkte.windows(2) {
                    fp_linie(t, rel(&s[0]), rel(&s[1]), ebene, w);
                }
            }
            Form::Rechteck { a, b } => {
                let e = [*a, Punkt::neu(b.x, a.y), *b, Punkt::neu(a.x, b.y), *a];
                for s in e.windows(2) {
                    fp_linie(t, rel(&s[0]), rel(&s[1]), ebene, w);
                }
            }
            Form::Kreis { mitte, radius } | Form::Scheibe { mitte, radius } => {
                let rand = Punkt::neu(mitte.x + *radius, mitte.y);
                let fuellen = if matches!(f, Form::Scheibe { .. }) {
                    "solid"
                } else {
                    "none"
                };
                let _ = writeln!(
                    t,
                    "    (fp_circle (center {}) (end {}) (stroke (width {w}) (type solid)) (fill {fuellen}) (layer \"{ebene}\"))",
                    xy(rel(mitte)),
                    xy(rel(&rand))
                );
            }
            Form::Bogen { mitte, start, ende } => {
                // Als kurze Linien (wie im Gerber), damit die Richtung sicher stimmt
                let p = crate::fertigung::bogen_punkte(*mitte, *start, *ende);
                for s in p.windows(2) {
                    fp_linie(t, rel(&s[0]), rel(&s[1]), ebene, w);
                }
            }
            Form::Flaeche { punkte } => {
                let pts: Vec<String> = punkte
                    .iter()
                    .map(|p| format!("(xy {})", xy(rel(p))))
                    .collect();
                let _ = writeln!(
                    t,
                    "    (fp_poly (pts {}) (stroke (width 0) (type solid)) (fill solid) (layer \"{ebene}\"))",
                    pts.join(" ")
                );
            }
            Form::Text {
                position,
                text,
                hoehe,
            } => {
                let h = z(hoehe.0);
                let _ = writeln!(
                    t,
                    "    (fp_text user {} (at {}) (layer \"{ebene}\") (effects (font (size {h} {h}) (thickness 0.15))))",
                    q(text),
                    xy(rel(position))
                );
            }
        }
    }
}

/// Ein Footprint mit Pads, Druck, Fab-Umriss und Courtyard.
fn footprint(
    t: &mut String,
    teil: &PlatinenTeil,
    platine: &Platine,
    netze: &BTreeMap<String, usize>,
    werte: &BTreeMap<&str, &str>,
) {
    let Some(fp) = platine.footprint_von(teil) else {
        return;
    };
    let s = seite(teil);
    let lage = &teil.lage;
    let _ = writeln!(t, "  (footprint {} (layer \"{s}Cu\")", q(&fp.name));
    let _ = writeln!(t, "    (at {})", ab(lage.position));
    let (ca, cb) = (lage.anwenden(fp.courtyard.0), lage.anwenden(fp.courtyard.1));
    let oben = Punkt::neu(
        ecad_core::Laenge(0),
        ecad_core::Laenge(ca.y.0.min(cb.y.0) - lage.position.y.0 - 1_000_000),
    );
    let _ = writeln!(
        t,
        "    (fp_text reference {} (at {}) (layer \"{s}SilkS\") (effects (font (size 1 1) (thickness 0.15))))",
        q(&teil.kennzeichen),
        xy(oben)
    );
    let _ = writeln!(
        t,
        "    (fp_text value {} (at 0 0) (layer \"{s}Fab\") (effects (font (size 1 1) (thickness 0.15))))",
        q(werte.get(&*teil.kennzeichen).unwrap_or(&fp.name.as_str()))
    );
    fp_formen(t, &fp.druck, lage, &format!("{s}SilkS"));
    fp_formen(t, &fp.umriss, lage, &format!("{s}Fab"));
    let (ra, rb) = (ca - lage.position, cb - lage.position);
    let _ = writeln!(
        t,
        "    (fp_rect (start {}) (end {}) (stroke (width 0.05) (type solid)) (fill none) (layer \"{s}CrtYd\"))",
        xy(ra),
        xy(rb)
    );
    for pad in &fp.pads {
        let (a, b) = pad.grenzen();
        let (a, b) = (lage.anwenden(a), lage.anwenden(b));
        let (w, h) = ((b.x.0 - a.x.0).abs(), (b.y.0 - a.y.0).abs());
        let mitte = lage.anwenden(pad.position) - lage.position;
        let form = match pad.form {
            PadForm::Rund => "circle",
            PadForm::Rechteck => "rect",
            PadForm::Oval => "oval",
            PadForm::Abgerundet => "roundrect",
        };
        let (art, bohrung, ebenen) = match pad.art {
            PadArt::Tht { bohrung } => (
                "thru_hole",
                format!(" (drill {})", z(bohrung.0)),
                "\"*.Cu\" \"*.Mask\"".to_string(),
            ),
            PadArt::Smd => (
                "smd",
                String::new(),
                format!("\"{s}Cu\" \"{s}Paste\" \"{s}Mask\""),
            ),
        };
        let rund = if pad.form == PadForm::Abgerundet {
            " (roundrect_rratio 0.25)"
        } else {
            ""
        };
        let n = teil
            .netze
            .get(&pad.nummer)
            .map(String::as_str)
            .unwrap_or("");
        let _ = writeln!(
            t,
            "    (pad {} {art} {form} (at {}) (size {} {}){bohrung} (layers {ebenen}){rund} {})",
            q(&pad.nummer),
            xy(mitte),
            z(w),
            z(h),
            netz(netze, n)
        );
    }
    t.push_str("  )\n");
}

/// Werte aus dem Schaltplan, z. B. "-R1" → "1k".
fn werte(projekt: &Projekt) -> BTreeMap<&str, &str> {
    let mut werte = BTreeMap::new();
    for t in projekt.blaetter.iter().flat_map(|b| &b.bauteile) {
        if let Some(w) = t.wert() {
            werte.entry(t.kennzeichen.as_str()).or_insert(w);
        }
    }
    werte
}

/// Ganze Platine als .kicad_pcb-Text. Aus dem Projekt kommen die Werte ("1k").
pub fn kicad_pcb(projekt: &Projekt, platine: &Platine) -> String {
    let netze = netz_nummern(platine);
    let mut t = String::from("(kicad_pcb (version 20221018) (generator \"jojotechlab-cad\")\n");
    let _ = writeln!(t, "  (general (thickness {}))", z(platine.dicke.0));
    t.push_str("  (paper \"A4\")\n");
    t.push_str(&lagen(platine));
    t.push_str("  (setup (pad_to_mask_clearance 0.05))\n");
    t.push_str("  (net 0 \"\")\n");
    for (name, nr) in &netze {
        let _ = writeln!(t, "  (net {nr} {})", q(name));
    }
    let werte = werte(projekt);
    for teil in &platine.teile {
        footprint(&mut t, teil, platine, &netze, &werte);
    }
    let (a, b) = platine.umriss;
    let _ = writeln!(
        t,
        "  (gr_rect (start {}) (end {}) (stroke (width 0.1) (type solid)) (fill none) (layer \"Edge.Cuts\"))",
        ab(a),
        ab(b)
    );
    for bahn in &platine.bahnen {
        // Strecken der Länge 0 mag KiCad nicht
        for (a, b) in bahn.strecken().filter(|(a, b)| a != b) {
            let _ = writeln!(
                t,
                "  (segment (start {}) (end {}) (width {}) (layer \"{}\") {})",
                ab(a),
                ab(b),
                z(bahn.breite.0),
                lagen_name(bahn.lage),
                netz_nr(&netze, &bahn.netz)
            );
        }
    }
    for f in &platine.flaechen {
        // Rechteck wie im Gerber (Randabstand schon abgezogen); KiCad füllt selbst (Taste B)
        let crate::geometrie::Geo::Feld(a, b) = crate::kupfer::flaeche_geo(platine, f) else {
            continue;
        };
        let p = |x: f64, y: f64| format!("(xy {})", ab(Punkt::mm_f(x, y)));
        let abstand = z(platine.regeln.abstand.0);
        let _ = writeln!(
            t,
            "  (zone (net {}) (net_name {}) (layer \"{}\") (hatch edge 0.5) (connect_pads yes (clearance {abstand})) (min_thickness 0.25) (fill yes (thermal_gap 0.5) (thermal_bridge_width 0.5)) (polygon (pts {} {} {} {})))",
            netze.get(&f.netz).copied().unwrap_or(0),
            q(&f.netz),
            lagen_name(f.lage),
            p(a.0, a.1),
            p(b.0, a.1),
            p(b.0, b.1),
            p(a.0, b.1)
        );
    }
    for v in &platine.vias {
        let _ = writeln!(
            t,
            "  (via (at {}) (size {}) (drill {}) (layers \"F.Cu\" \"B.Cu\") {})",
            ab(v.position),
            z(v.durchmesser.0),
            z(v.bohrung.0),
            netz_nr(&netze, &v.netz)
        );
    }
    t.push_str(")\n");
    t
}
