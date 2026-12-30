//! Import von KiCad-Symbolen (`.kicad_sym`).
//!
//! Lizenz: Die offiziellen KiCad-Bibliotheken stehen unter CC-BY-SA 4.0 mit der
//! "KiCad libraries exception". Symbole in eigenen Plänen nutzen ist frei;
//! wer eine Bibliothek mit diesen Symbolen weitergibt, muss die Quelle nennen und
//! die Lizenz beibehalten. Darum speichert jedes importierte Symbol seine `Quelle`.
//!
//! Umrechnung:
//! - KiCad: mm, Y nach OBEN, Raster 1,27/2,54 mm. JojoTechLab CAD: Y nach UNTEN, Raster 2,5 mm.
//! - Wir skalieren mit 2,5/2,54, damit Pins vom 2,54-Raster auf das 2,5-Raster fallen,
//!   und verschieben das Symbol so, dass der erste Pin genau auf dem Raster liegt.
//! - Bögen werden als Linienzug genähert.
//! - Nur Teil 1 (Unit 1) und Grundform (Style 1); abgeleitete Symbole ("extends") nicht.

use std::collections::BTreeSet;

use ecad_core::{Form, Laenge, PinArt, PinDef, Punkt, Quelle, SymbolArt, SymbolDef};

use crate::sexpr::{Knoten, lesen};

/// Lizenz der offiziellen KiCad-Bibliotheken (SPDX-Schreibweise).
pub const KICAD_LIZENZ: &str = "CC-BY-SA-4.0 WITH KiCad-libraries-exception";

/// Maßstab KiCad → JojoTechLab CAD (2,54-mm-Raster → 2,5-mm-Raster).
const MASSSTAB: f64 = 2.5 / 2.54;

/// Ergebnis eines Imports.
#[derive(Debug, Clone, Default)]
pub struct Import {
    pub symbole: Vec<SymbolDef>,
    /// Hinweise, z. B. "SW_DPDT: abgeleitetes Symbol, übersprungen"
    pub hinweise: Vec<String>,
}

/// Fehler beim Import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportFehler {
    Lesen(String),
    KeineBibliothek,
}

impl std::fmt::Display for ImportFehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImportFehler::Lesen(t) => write!(f, "Datei nicht lesbar: {t}"),
            ImportFehler::KeineBibliothek => write!(f, "Keine KiCad-Symbolbibliothek"),
        }
    }
}

impl std::error::Error for ImportFehler {}

/// Punkt aus KiCad-Koordinaten (mm, Y oben) in JojoTechLab CAD (nm, Y unten), skaliert.
fn punkt(x: f64, y: f64) -> (f64, f64) {
    (x * MASSSTAB, -y * MASSSTAB)
}

fn xy(k: &Knoten) -> Option<(f64, f64)> {
    Some(punkt(k.zahl(0)?, k.zahl(1)?))
}

/// Kennbuchstabe aus der KiCad-Referenz, z. B. "SW" → "S", "R" → "R", "K" → "K".
fn kennbuchstabe(referenz: &str) -> String {
    let buchstaben: String = referenz
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect();
    match buchstaben.as_str() {
        "SW" => "S".into(),
        "" => "A".into(),
        b => b.to_string(),
    }
}

/// Art raten: Relais-Spule, Schließer/Öffner (nur sicher erkennbar an Stichworten).
fn art_raten(name: &str, stichworte: &str) -> SymbolArt {
    let t = format!("{} {}", name, stichworte).to_lowercase();
    if t.contains("normally-closed") || t.contains("_nc") {
        SymbolArt::Oeffner
    } else if t.contains("normally-open") || t.contains("_no") || t.contains("sw_push") {
        SymbolArt::Schliesser
    } else {
        SymbolArt::Allgemein
    }
}

/// Teil-Symbol "Name_Unit_Style" gehört dazu, wenn Unit 0 oder 1 und Style 0 oder 1.
fn teil_passt(name: &str) -> bool {
    let mut teile = name.rsplitn(3, '_');
    let style = teile.next().and_then(|t| t.parse::<u32>().ok());
    let unit = teile.next().and_then(|t| t.parse::<u32>().ok());
    matches!((unit, style), (Some(0 | 1), Some(0 | 1)))
}

/// Bogen durch Start, Mitte, Ende als Linienzug (12 Stücke).
fn bogen(a: (f64, f64), m: (f64, f64), e: (f64, f64)) -> Vec<(f64, f64)> {
    // Kreismittelpunkt aus drei Punkten
    let d = 2.0 * (a.0 * (m.1 - e.1) + m.0 * (e.1 - a.1) + e.0 * (a.1 - m.1));
    if d.abs() < 1e-9 {
        return vec![a, e]; // auf einer Geraden
    }
    let q = |p: (f64, f64)| p.0 * p.0 + p.1 * p.1;
    let cx = (q(a) * (m.1 - e.1) + q(m) * (e.1 - a.1) + q(e) * (a.1 - m.1)) / d;
    let cy = (q(a) * (e.0 - m.0) + q(m) * (a.0 - e.0) + q(e) * (m.0 - a.0)) / d;
    let r = ((a.0 - cx).powi(2) + (a.1 - cy).powi(2)).sqrt();
    let w = |p: (f64, f64)| (p.1 - cy).atan2(p.0 - cx);
    let (wa, wm, we) = (w(a), w(m), w(e));
    // Richtung so wählen, dass die Mitte auf dem Bogen liegt
    let tau = std::f64::consts::TAU;
    let norm = |x: f64| x.rem_euclid(tau);
    let mut spanne = norm(we - wa);
    if norm(wm - wa) > spanne {
        spanne -= tau;
    }
    (0..=12)
        .map(|i| {
            let t = wa + spanne * i as f64 / 12.0;
            (cx + r * t.cos(), cy + r * t.sin())
        })
        .collect()
}

/// Ein KiCad-Symbol umwandeln. `None` + Hinweis, wenn es nicht geht.
fn symbol_umwandeln(
    s: &Knoten,
    bibliothek: &str,
    herkunft: &str,
    lizenz: &str,
    hinweise: &mut Vec<String>,
) -> Option<SymbolDef> {
    let name = s.text(0)?.to_string();
    if s.kind("extends").is_some() {
        hinweise.push(format!(
            "{name}: abgeleitetes Symbol (extends), übersprungen"
        ));
        return None;
    }
    let eigenschaft = |n: &str| {
        s.alle("property")
            .find(|p| p.text(0) == Some(n))
            .and_then(|p| p.text(1))
            .unwrap_or("")
            .to_string()
    };
    let referenz = eigenschaft("Reference");
    let stichworte = eigenschaft("ki_keywords");

    // Grafik und Pins sammeln (in mm, schon umgerechnet)
    let mut linien: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut rechtecke = Vec::new();
    let mut kreise = Vec::new();
    // Gefüllte Formen (KiCad: fill type "outline" = mit Strichfarbe gefüllt)
    let mut flaechen: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut scheiben = Vec::new();
    let mut boegen = Vec::new();
    let gefuellt = |k: &Knoten| {
        k.kind("fill")
            .and_then(|f| f.kind("type"))
            .and_then(|t| t.text(0))
            == Some("outline")
    };
    let mut texte = Vec::new();
    // Anschlüsse, der Ort noch in mm wie in der Datei
    let mut pins: Vec<((f64, f64), PinDef)> = Vec::new();
    // Symbol-weite Schalter: (pin_numbers hide) / (pin_names hide)
    let versteckt = |was: &str| {
        s.kind(was).is_some_and(|k| {
            k.kinder().iter().any(|c| {
                c.atom() == Some("hide") || (c.name() == Some("hide") && c.text(0) != Some("no"))
            })
        })
    };
    let (nummern_aus, namen_aus) = (versteckt("pin_numbers"), versteckt("pin_names"));
    // Mehrere Einheiten (z. B. 4 Gatter in einem Gehäuse): nur die erste kommt mit
    let einheiten = s
        .alle("symbol")
        .filter_map(|t| t.text(0)?.rsplit('_').nth(1)?.parse::<u32>().ok())
        .max()
        .unwrap_or(1);
    if einheiten > 1 {
        hinweise.push(format!(
            "{name}: hat {einheiten} Teile, nur Teil 1 übernommen (Pins der anderen fehlen!)"
        ));
    }
    let mut teile: Vec<&Knoten> = vec![s];
    teile.extend(
        s.alle("symbol")
            .filter(|t| t.text(0).is_some_and(teil_passt)),
    );
    for teil in teile {
        for k in teil.kinder() {
            match k.name() {
                Some("polyline") => {
                    let pts: Vec<_> = k
                        .kind("pts")
                        .map(|p| p.alle("xy").filter_map(xy).collect())
                        .unwrap_or_default();
                    if pts.len() >= 3 && gefuellt(k) {
                        flaechen.push(pts);
                    } else if pts.len() >= 2 {
                        linien.push(pts);
                    }
                }
                Some("rectangle") => {
                    if let (Some(a), Some(b)) =
                        (k.kind("start").and_then(xy), k.kind("end").and_then(xy))
                    {
                        if gefuellt(k) {
                            flaechen.push(vec![a, (b.0, a.1), b, (a.0, b.1)]);
                        } else {
                            rechtecke.push((a, b));
                        }
                    }
                }
                Some("circle") => {
                    if let (Some(c), Some(r)) = (
                        k.kind("center").and_then(xy),
                        k.kind("radius").and_then(|r| r.zahl(0)),
                    ) {
                        if gefuellt(k) {
                            scheiben.push((c, r * MASSSTAB));
                        } else {
                            kreise.push((c, r * MASSSTAB));
                        }
                    }
                }
                Some("arc") => {
                    if let (Some(a), Some(m), Some(e)) = (
                        k.kind("start").and_then(xy),
                        k.kind("mid").and_then(xy),
                        k.kind("end").and_then(xy),
                    ) {
                        boegen.push((a, m, e));
                    }
                }
                Some("text") => {
                    if let (Some(t), Some(at)) = (k.text(0), k.kind("at").and_then(xy)) {
                        texte.push((at, t.to_string()));
                    }
                }
                Some("pin") => {
                    let Some(at) = k.kind("at") else { continue };
                    let (Some(x), Some(y)) = (at.zahl(0), at.zahl(1)) else {
                        continue;
                    };
                    let winkel = at.zahl(2).unwrap_or(0.0).to_radians();
                    let laenge = k.kind("length").and_then(|l| l.zahl(0)).unwrap_or(0.0);
                    let nummer = k
                        .kind("number")
                        .and_then(|n| n.text(0))
                        .unwrap_or("")
                        .to_string();
                    let anschluss = punkt(x, y);
                    // Pin-Linie vom Anschluss zum Körper
                    let innen = punkt(x + laenge * winkel.cos(), y + laenge * winkel.sin());
                    if laenge > 0.0 {
                        linien.push(vec![anschluss, innen]);
                    }
                    // Elektrische Art: (pin <art> <form> ...)
                    let art = match k.text(0) {
                        Some("input") => PinArt::Eingang,
                        Some("output") | Some("open_collector") | Some("open_emitter") => {
                            PinArt::Ausgang
                        }
                        Some("bidirectional") | Some("tri_state") => PinArt::Bidirektional,
                        Some("power_in") | Some("power_out") => PinArt::Versorgung,
                        _ => PinArt::Passiv,
                    };
                    let pin_name = k
                        .kind("name")
                        .and_then(|n| n.text(0))
                        .filter(|n| *n != "~")
                        .unwrap_or("")
                        .to_string();
                    let pin = PinDef {
                        nummer,
                        name: pin_name,
                        art,
                        // Unbenutzte Anschlüsse eines ICs soll die Prüfung nicht melden
                        darf_offen: matches!(k.text(0), Some("no_connect" | "free")),
                        ..Default::default()
                    };
                    pins.push((anschluss, pin));
                }
                _ => {}
            }
        }
    }
    if pins.is_empty()
        && linien.is_empty()
        && rechtecke.is_empty()
        && kreise.is_empty()
        && flaechen.is_empty()
        && scheiben.is_empty()
        && boegen.is_empty()
    {
        hinweise.push(format!("{name}: leer, übersprungen"));
        return None;
    }

    // Verschieben: erster Pin genau auf das 2,5-mm-Raster
    let raster = Laenge::mm_f(2.5);
    let nm = |p: (f64, f64)| Punkt::neu(Laenge::mm_f(p.0), Laenge::mm_f(p.1));
    let versatz = pins
        .first()
        .map(|(p, _)| {
            let q = nm(*p);
            q.auf_raster(raster) - q
        })
        .unwrap_or_default();
    let p = |x: (f64, f64)| nm(x) + versatz;

    let mut grafik: Vec<Form> = Vec::new();
    for l in linien {
        grafik.push(Form::Linie {
            punkte: l.into_iter().map(p).collect(),
        });
    }
    for (a, b) in rechtecke {
        let (a, b) = (p(a), p(b));
        grafik.push(Form::Rechteck {
            a: Punkt::neu(a.x.min(b.x), a.y.min(b.y)),
            b: Punkt::neu(a.x.max(b.x), a.y.max(b.y)),
        });
    }
    for (c, r) in kreise {
        grafik.push(Form::Kreis {
            mitte: p(c),
            radius: Laenge::mm_f(r),
        });
    }
    for (a, m, e) in boegen {
        match ecad_core::grafik::bogen_aus_drei_punkten(p(a), p(m), p(e)) {
            Some((mitte, start, ende)) => grafik.push(Form::Bogen { mitte, start, ende }),
            // Punkte auf einer Geraden: als Linie
            None => grafik.push(Form::Linie {
                punkte: bogen(a, m, e).into_iter().map(p).collect(),
            }),
        }
    }
    for f in flaechen {
        grafik.push(Form::Flaeche {
            punkte: f.into_iter().map(p).collect(),
        });
    }
    for (c, r) in scheiben {
        grafik.push(Form::Scheibe {
            mitte: p(c),
            radius: Laenge::mm_f(r),
        });
    }
    for (at, t) in texte {
        grafik.push(Form::Text {
            position: p(at),
            text: t,
            hoehe: Laenge::mm_f(1.25),
        });
    }
    // Doppelte Pin-Nummern (z. B. versteckte Stromversorgung) nur einmal
    let mut gesehen = BTreeSet::new();
    let mut pin_defs = Vec::new();
    let mut neben_raster = 0;
    for (pos, pin) in pins {
        if !gesehen.insert(pin.nummer.clone()) {
            continue;
        }
        let position = p(pos);
        if position.auf_raster(raster) != position {
            neben_raster += 1;
        }
        pin_defs.push(PinDef {
            name_zeigen: !namen_aus && !pin.name.is_empty(),
            position,
            nummer_aus: nummern_aus,
            ..pin
        });
    }
    if neben_raster > 0 {
        hinweise.push(format!(
            "{name}: {neben_raster} Pin(s) liegen nicht auf dem 2,5-mm-Raster"
        ));
    }
    Some(SymbolDef {
        name: format!("{bibliothek}:{name}"),
        kennbuchstabe: kennbuchstabe(&referenz),
        art: art_raten(&name, &stichworte),
        pins: pin_defs,
        grafik,
        quelle: Some(Quelle {
            herkunft: herkunft.to_string(),
            lizenz: lizenz.to_string(),
        }),
        verbunden: Vec::new(),
        einpolig: false,
    })
}

/// Text einer `.kicad_sym`-Datei importieren.
/// `bibliothek` = Name für die Symbolnamen ("Device" → "Device:R"),
/// `herkunft` = was in der Quelle steht (z. B. Dateiname).
pub fn importieren(
    text: &str,
    bibliothek: &str,
    herkunft: &str,
    lizenz: &str,
) -> Result<Import, ImportFehler> {
    let wurzel = lesen(text).map_err(|e| ImportFehler::Lesen(e.0))?;
    if wurzel.name() != Some("kicad_symbol_lib") {
        return Err(ImportFehler::KeineBibliothek);
    }
    let mut import = Import::default();
    for s in wurzel.alle("symbol") {
        if let Some(sym) = symbol_umwandeln(s, bibliothek, herkunft, lizenz, &mut import.hinweise) {
            import.symbole.push(sym);
        }
    }
    Ok(import)
}

/// Datei oder Ordner (`.kicad_symdir`, ab KiCad 10: ein Symbol je Datei) importieren.
pub fn datei_importieren(pfad: &std::path::Path) -> Result<Import, String> {
    let bibliothek = pfad
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("kicad")
        .to_string();
    let mut dateien = Vec::new();
    let mut bib = bibliothek.clone();
    if pfad.is_dir() {
        for e in std::fs::read_dir(pfad).map_err(|e| e.to_string())? {
            let p = e.map_err(|e| e.to_string())?.path();
            if p.extension().is_some_and(|x| x == "kicad_sym") {
                dateien.push(p);
            }
        }
        dateien.sort();
    } else {
        // Einzelne Datei aus einem .kicad_symdir: Bibliothek = Ordnername
        if let Some(ordner) = pfad
            .parent()
            .and_then(|o| o.file_stem())
            .and_then(|s| s.to_str())
            && pfad
                .parent()
                .is_some_and(|o| o.extension().is_some_and(|x| x == "kicad_symdir"))
        {
            bib = ordner.to_string();
        }
        dateien.push(pfad.to_path_buf());
    }
    let mut gesamt = Import::default();
    for d in dateien {
        let text = std::fs::read_to_string(&d).map_err(|e| format!("{}: {e}", d.display()))?;
        let name = d.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let herkunft = format!("KiCad: {bib}/{name}");
        let i = importieren(&text, &bib, &herkunft, KICAD_LIZENZ).map_err(|e| e.to_string())?;
        gesamt.symbole.extend(i.symbole);
        gesamt.hinweise.extend(i.hinweise);
    }
    Ok(gesamt)
}

#[cfg(test)]
mod tests;
