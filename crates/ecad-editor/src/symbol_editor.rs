//! Logik des Symbol-Editors: Symbole selbst zeichnen, Pins setzen, prüfen.
//! Ohne GUI, damit alles testbar bleibt.

use ecad_core::{Form, Laenge, PinDef, Punkt, SymbolArt, SymbolDef};

use crate::auswahl::abstand_zu_strecke;

mod pin_fang;
pub use pin_fang::{pin_setzen_am_ende, pin_ziel};

/// Standard-Raster für Pins (wie das Blatt-Raster). Leitungen treffen diese Pins ohne Knick.
pub const SYMBOL_RASTER: Laenge = Laenge(2_500_000);

/// Feinstes erlaubtes Pin-Raster (für enge Pins, z. B. kleine Bauteile).
pub const FEINSTES_RASTER: Laenge = Laenge(500_000);

/// Wählbare Pin-Raster im Symbol-Editor: 2,5 / 1,25 / 0,5 mm.
pub const PIN_RASTER_STUFEN: [Laenge; 3] = [SYMBOL_RASTER, Laenge(1_250_000), FEINSTES_RASTER];

/// Ein Teil des Symbols, das man anklicken kann.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Element {
    Form(usize),
    Pin(usize),
}

/// Neues, leeres Symbol.
pub fn leer(name: &str, kennbuchstabe: &str) -> SymbolDef {
    SymbolDef {
        name: name.into(),
        kennbuchstabe: kennbuchstabe.into(),
        art: SymbolArt::Allgemein,
        pins: Vec::new(),
        grafik: Vec::new(),
        quelle: None,
        verbunden: Vec::new(),
        einpolig: false,
    }
}

/// Nächste freie Pin-Nummer: höchste Zahl + 1 (sonst Anzahl + 1).
pub fn naechste_pinnummer(s: &SymbolDef) -> String {
    let hoechste = s
        .pins
        .iter()
        .filter_map(|p| p.nummer.parse::<u32>().ok())
        .max()
        .unwrap_or(0);
    let mut n = hoechste.max(s.pins.len() as u32) + 1;
    while s.pins.iter().any(|p| p.nummer == n.to_string()) {
        n += 1;
    }
    n.to_string()
}

/// Pin setzen (Position wird aufs Pin-Raster `raster` gezogen). Gibt die Nummer zurück.
/// `None`, wenn dort schon ein Pin sitzt.
pub fn pin_setzen(s: &mut SymbolDef, p: Punkt, raster: Laenge) -> Option<String> {
    let p = p.auf_raster(raster);
    if s.pins.iter().any(|x| x.position == p) {
        return None;
    }
    let nummer = naechste_pinnummer(s);
    s.pins.push(PinDef {
        nummer: nummer.clone(),
        name: String::new(),
        position: p,
        ..Default::default()
    });
    Some(nummer)
}

/// Abstand eines Punkts zu einer Form (in nm).
pub(crate) fn abstand(form: &Form, p: Punkt) -> f64 {
    match form {
        Form::Linie { punkte } => punkte
            .windows(2)
            .map(|w| abstand_zu_strecke(p, w[0], w[1]))
            .fold(f64::MAX, f64::min),
        Form::Rechteck { a, b } => {
            let ecken = [*a, Punkt::neu(b.x, a.y), *b, Punkt::neu(a.x, b.y), *a];
            ecken
                .windows(2)
                .map(|w| abstand_zu_strecke(p, w[0], w[1]))
                .fold(f64::MAX, f64::min)
        }
        Form::Kreis { mitte, radius } => {
            let dx = (p.x.0 - mitte.x.0) as f64;
            let dy = (p.y.0 - mitte.y.0) as f64;
            ((dx * dx + dy * dy).sqrt() - radius.0 as f64).abs()
        }
        Form::Text { position, .. } => {
            let dx = (p.x.0 - position.x.0) as f64;
            let dy = (p.y.0 - position.y.0) as f64;
            (dx * dx + dy * dy).sqrt()
        }
        Form::Bogen { .. } => form
            .umriss()
            .windows(2)
            .map(|w| abstand_zu_strecke(p, w[0], w[1]))
            .fold(f64::MAX, f64::min),
        // Gefüllt: Klick ins Innere trifft auch
        Form::Flaeche { punkte } => {
            if im_vieleck(punkte, p) {
                0.0
            } else {
                form.umriss()
                    .windows(2)
                    .map(|w| abstand_zu_strecke(p, w[0], w[1]))
                    .fold(f64::MAX, f64::min)
            }
        }
        Form::Scheibe { mitte, radius } => {
            let dx = (p.x.0 - mitte.x.0) as f64;
            let dy = (p.y.0 - mitte.y.0) as f64;
            ((dx * dx + dy * dy).sqrt() - radius.0 as f64).max(0.0)
        }
    }
}

/// Liegt `p` im Vieleck? (Strahl-Test)
fn im_vieleck(punkte: &[Punkt], p: Punkt) -> bool {
    let mut drin = false;
    let n = punkte.len();
    for i in 0..n {
        let (a, b) = (punkte[i], punkte[(i + n - 1) % n]);
        let (ax, ay, bx, by) = (a.x.0 as f64, a.y.0 as f64, b.x.0 as f64, b.y.0 as f64);
        let (px, py) = (p.x.0 as f64, p.y.0 as f64);
        if (ay > py) != (by > py) && px < (bx - ax) * (py - ay) / (by - ay) + ax {
            drin = !drin;
        }
    }
    drin
}

/// Was liegt bei `p`? Pins zuerst (sie sind klein), dann die nächste Form.
pub fn element_bei(s: &SymbolDef, p: Punkt, toleranz: Laenge) -> Option<Element> {
    let tol = toleranz.0 as f64;
    if let Some(i) = s.pins.iter().position(|x| {
        let dx = (x.position.x.0 - p.x.0) as f64;
        let dy = (x.position.y.0 - p.y.0) as f64;
        (dx * dx + dy * dy).sqrt() <= tol
    }) {
        return Some(Element::Pin(i));
    }
    s.grafik
        .iter()
        .enumerate()
        .map(|(i, f)| (i, abstand(f, p)))
        .filter(|(_, d)| *d <= tol)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| Element::Form(i))
}

/// Element entfernen. Pins verlieren dabei auch interne Verbindungen.
pub fn element_loeschen(s: &mut SymbolDef, e: Element) {
    match e {
        Element::Form(i) if i < s.grafik.len() => {
            s.grafik.remove(i);
        }
        Element::Pin(i) if i < s.pins.len() => {
            let nummer = s.pins.remove(i).nummer;
            for gruppe in &mut s.verbunden {
                gruppe.retain(|n| *n != nummer);
            }
            s.verbunden.retain(|g| g.len() > 1);
        }
        _ => {}
    }
}

/// Probleme, die das Speichern verhindern. Leer = alles in Ordnung.
pub fn pruefen(s: &SymbolDef) -> Vec<String> {
    let mut fehler = Vec::new();
    if s.name.trim().is_empty() {
        fehler.push("Name fehlt".to_string());
    }
    if s.kennbuchstabe.trim().is_empty() {
        fehler.push("Kennbuchstabe fehlt (z. B. K, S, X)".to_string());
    }
    if s.pins.is_empty() {
        fehler.push("Mindestens ein Anschluss (Pin) nötig".to_string());
    }
    let mut nummern = std::collections::BTreeSet::new();
    for p in &s.pins {
        if p.nummer.trim().is_empty() {
            fehler.push("Ein Pin hat keine Nummer".to_string());
        } else if !nummern.insert(p.nummer.as_str()) {
            fehler.push(format!("Pin-Nummer {} gibt es doppelt", p.nummer));
        }
        if p.position.auf_raster(FEINSTES_RASTER) != p.position {
            fehler.push(format!("Pin {} liegt nicht im 0,5-mm-Raster", p.nummer));
        }
    }
    fehler
}

/// Hinweise, die das Speichern NICHT verhindern.
/// Pins neben dem 2,5-mm-Raster: Leitungen verbinden sich (über den Fang), bekommen aber kleine Knicke.
pub fn hinweise(s: &SymbolDef) -> Vec<String> {
    let neben: Vec<&str> = s
        .pins
        .iter()
        .filter(|p| {
            p.position.auf_raster(FEINSTES_RASTER) == p.position
                && p.position.auf_raster(SYMBOL_RASTER) != p.position
        })
        .map(|p| p.nummer.as_str())
        .collect();
    if neben.is_empty() {
        Vec::new()
    } else {
        vec![format!(
            "Pin {} nicht im 2,5-mm-Raster: Leitungen bekommen dort kleine Knicke, Pins im Plan heranzoomen",
            neben.join(", ")
        )]
    }
}

// ---------------------------------------------------------------------------
// Bearbeiten: Auswahl, Verschieben, Kopieren, Drehen, Spiegeln
// ---------------------------------------------------------------------------

/// Kleinstes Rechteck um eine Form: (links oben, rechts unten).
pub(crate) fn form_rahmen(form: &Form) -> (Punkt, Punkt) {
    match form {
        Form::Linie { punkte } => {
            let mut a = punkte.first().copied().unwrap_or_default();
            let mut b = a;
            for p in punkte {
                a = Punkt::neu(a.x.min(p.x), a.y.min(p.y));
                b = Punkt::neu(b.x.max(p.x), b.y.max(p.y));
            }
            (a, b)
        }
        Form::Rechteck { a, b } => (
            Punkt::neu(a.x.min(b.x), a.y.min(b.y)),
            Punkt::neu(a.x.max(b.x), a.y.max(b.y)),
        ),
        Form::Kreis { mitte, radius } => (
            Punkt::neu(mitte.x - *radius, mitte.y - *radius),
            Punkt::neu(mitte.x + *radius, mitte.y + *radius),
        ),
        Form::Text { position, .. } => (*position, *position),
        Form::Bogen { .. } | Form::Flaeche { .. } | Form::Scheibe { .. } => form.grenzen(),
    }
}

/// Rahmen um die gewählten Elemente. `None`, wenn nichts gewählt ist.
pub fn rahmen(s: &SymbolDef, auswahl: &[Element]) -> Option<(Punkt, Punkt)> {
    let mut ergebnis: Option<(Punkt, Punkt)> = None;
    for e in auswahl {
        let (a, b) = match *e {
            Element::Form(i) => match s.grafik.get(i) {
                Some(f) => form_rahmen(f),
                None => continue,
            },
            Element::Pin(i) => match s.pins.get(i) {
                Some(p) => (p.position, p.position),
                None => continue,
            },
        };
        ergebnis = Some(match ergebnis {
            None => (a, b),
            Some((x, y)) => (
                Punkt::neu(x.x.min(a.x), x.y.min(a.y)),
                Punkt::neu(y.x.max(b.x), y.y.max(b.y)),
            ),
        });
    }
    ergebnis
}

/// Alle Elemente des Symbols (für "alles markieren").
pub fn alle(s: &SymbolDef) -> Vec<Element> {
    (0..s.grafik.len())
        .map(Element::Form)
        .chain((0..s.pins.len()).map(Element::Pin))
        .collect()
}

/// Elemente, die ganz im Rechteck a–b liegen (Auswahl-Rahmen).
pub fn im_rechteck(s: &SymbolDef, a: Punkt, b: Punkt) -> Vec<Element> {
    let (min, max) = (
        Punkt::neu(a.x.min(b.x), a.y.min(b.y)),
        Punkt::neu(a.x.max(b.x), a.y.max(b.y)),
    );
    let drin = |p: Punkt| p.x >= min.x && p.x <= max.x && p.y >= min.y && p.y <= max.y;
    alle(s)
        .into_iter()
        .filter(|e| match rahmen(s, &[*e]) {
            Some((x, y)) => drin(x) && drin(y),
            None => false,
        })
        .collect()
}

/// Alle Punkte einer Form zum Ändern.
pub(crate) fn form_punkte(form: &mut Form) -> Vec<&mut Punkt> {
    match form {
        Form::Linie { punkte } => punkte.iter_mut().collect(),
        Form::Rechteck { a, b } => vec![a, b],
        Form::Kreis { mitte, .. } => vec![mitte],
        Form::Text { position, .. } => vec![position],
        Form::Bogen { mitte, start, ende } => vec![mitte, start, ende],
        Form::Flaeche { punkte } => punkte.iter_mut().collect(),
        Form::Scheibe { mitte, .. } => vec![mitte],
    }
}

/// Funktion `f` auf alle Punkte der gewählten Elemente anwenden.
fn umrechnen(s: &mut SymbolDef, auswahl: &[Element], f: impl Fn(Punkt) -> Punkt) {
    for e in auswahl {
        match *e {
            Element::Form(i) => {
                if let Some(form) = s.grafik.get_mut(i) {
                    for p in form_punkte(form) {
                        *p = f(*p);
                    }
                    // Rechteck wieder als links-oben / rechts-unten speichern
                    if let Form::Rechteck { a, b } = form {
                        let (x, y) = (*a, *b);
                        *a = Punkt::neu(x.x.min(y.x), x.y.min(y.y));
                        *b = Punkt::neu(x.x.max(y.x), x.y.max(y.y));
                    }
                }
            }
            Element::Pin(i) => {
                if let Some(p) = s.pins.get_mut(i) {
                    p.position = f(p.position);
                }
            }
        }
    }
}

/// Sind Pins in der Auswahl? Dann muss alles im 2,5-mm-Raster bleiben.
pub fn hat_pins(auswahl: &[Element]) -> bool {
    auswahl.iter().any(|e| matches!(e, Element::Pin(_)))
}

/// Gewählte Elemente um `delta` verschieben.
/// Mit Pins wird `delta` aufs Pin-Raster gezogen, damit Pins im Raster bleiben.
pub fn verschieben(s: &mut SymbolDef, auswahl: &[Element], delta: Punkt, raster: Laenge) {
    let delta = if hat_pins(auswahl) {
        delta.auf_raster(raster)
    } else {
        delta
    };
    umrechnen(s, auswahl, |p| p + delta);
}

/// Drehpunkt: Mitte des Rahmens, aufs 2,5-mm-Raster gezogen
/// (dann landen gedrehte Pins wieder im Raster). Leere Auswahl = Ursprung.
fn drehpunkt(s: &SymbolDef, auswahl: &[Element], raster: Laenge) -> Punkt {
    match rahmen(s, auswahl) {
        Some((a, b)) => {
            Punkt::neu(Laenge((a.x.0 + b.x.0) / 2), Laenge((a.y.0 + b.y.0) / 2)).auf_raster(raster)
        }
        None => Punkt::default(),
    }
}

/// Leere Auswahl heißt: ganzes Symbol um den Ursprung (0|0).
fn oder_alles(s: &SymbolDef, auswahl: &[Element], raster: Laenge) -> (Vec<Element>, Punkt) {
    if auswahl.is_empty() {
        (alle(s), Punkt::default())
    } else {
        (auswahl.to_vec(), drehpunkt(s, auswahl, raster))
    }
}

/// Um 90° drehen (gegen den Uhrzeigersinn, wie beim Bauteil auf dem Blatt).
pub fn drehen(s: &mut SymbolDef, auswahl: &[Element], raster: Laenge) {
    let (auswahl, m) = oder_alles(s, auswahl, raster);
    umrechnen(s, &auswahl, |p| {
        let d = p - m;
        m + Punkt::neu(d.y, -d.x)
    });
}

/// Spiegeln. `waagrecht = true`: links ↔ rechts, sonst oben ↔ unten.
pub fn spiegeln(s: &mut SymbolDef, auswahl: &[Element], waagrecht: bool, raster: Laenge) {
    let (auswahl, m) = oder_alles(s, auswahl, raster);
    umrechnen(s, &auswahl, |p| {
        if waagrecht {
            Punkt::neu(m.x + m.x - p.x, p.y)
        } else {
            Punkt::neu(p.x, m.y + m.y - p.y)
        }
    });
    // Gespiegelte Bögen laufen andersherum: Start und Ende tauschen
    for e in &auswahl {
        if let Element::Form(i) = *e
            && let Some(Form::Bogen { start, ende, .. }) = s.grafik.get_mut(i)
        {
            std::mem::swap(start, ende);
        }
    }
}

/// Füllung der gewählten Formen an/aus (Rechteck, Kreis, Linienzug ab 3 Punkten).
/// Gibt die Anzahl geänderter Formen zurück.
pub fn fuellung_umschalten(s: &mut SymbolDef, auswahl: &[Element]) -> usize {
    let mut n = 0;
    for e in auswahl {
        if let Element::Form(i) = *e
            && let Some(f) = s.grafik.get_mut(i)
            && let Some(neu) = f.fuellung_umschalten()
        {
            *f = neu;
            n += 1;
        }
    }
    n
}

/// Zwischenablage des Symbol-Editors.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ablage {
    pub formen: Vec<Form>,
    pub pins: Vec<PinDef>,
}

impl Ablage {
    pub fn ist_leer(&self) -> bool {
        self.formen.is_empty() && self.pins.is_empty()
    }
}

/// Gewählte Elemente in die Ablage kopieren.
pub fn kopieren(s: &SymbolDef, auswahl: &[Element]) -> Ablage {
    let mut ablage = Ablage::default();
    for e in auswahl {
        match *e {
            Element::Form(i) => ablage.formen.extend(s.grafik.get(i).cloned()),
            Element::Pin(i) => ablage.pins.extend(s.pins.get(i).cloned()),
        }
    }
    ablage
}

/// Ablage um `delta` versetzt einfügen. Gibt die neuen Elemente zurück (für die Auswahl).
/// Eingefügte Pins bekommen neue Nummern. Pins auf belegten Stellen werden ausgelassen.
pub fn einfuegen(s: &mut SymbolDef, ablage: &Ablage, delta: Punkt, raster: Laenge) -> Vec<Element> {
    let delta = if ablage.pins.is_empty() {
        delta
    } else {
        delta.auf_raster(raster)
    };
    let mut neu = Vec::new();
    for f in &ablage.formen {
        let mut f = f.clone();
        for p in form_punkte(&mut f) {
            *p = *p + delta;
        }
        s.grafik.push(f);
        neu.push(Element::Form(s.grafik.len() - 1));
    }
    for p in &ablage.pins {
        if pin_setzen(s, p.position + delta, raster).is_some() {
            let i = s.pins.len() - 1;
            // Eigenschaften mitnehmen, nur Nummer und Ort sind neu
            let nummer = std::mem::take(&mut s.pins[i].nummer);
            let position = s.pins[i].position;
            s.pins[i] = PinDef {
                nummer,
                position,
                ..p.clone()
            };
            neu.push(Element::Pin(i));
        }
    }
    neu
}

/// Mehrere Elemente löschen (von hinten, damit die Nummern stimmen).
pub fn elemente_loeschen(s: &mut SymbolDef, auswahl: &[Element]) {
    let mut formen: Vec<usize> = auswahl
        .iter()
        .filter_map(|e| match e {
            Element::Form(i) => Some(*i),
            _ => None,
        })
        .collect();
    let mut pins: Vec<usize> = auswahl
        .iter()
        .filter_map(|e| match e {
            Element::Pin(i) => Some(*i),
            _ => None,
        })
        .collect();
    formen.sort_unstable();
    formen.dedup();
    pins.sort_unstable();
    pins.dedup();
    for i in formen.into_iter().rev() {
        element_loeschen(s, Element::Form(i));
    }
    for i in pins.into_iter().rev() {
        element_loeschen(s, Element::Pin(i));
    }
}

#[cfg(test)]
mod tests;
