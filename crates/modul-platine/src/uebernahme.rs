//! Übernahme Schaltplan → Platine (wie „Platine aktualisieren“).
//!
//! 1. Bauteile der gewählten Blätter sammeln (gleiches Kennzeichen = ein Teil)
//! 2. Footprint: aus dem Artikel (Datenbank), sonst Standard-Vorschlag
//! 3. Pins über die Pin-Pad-Zuordnung auf Pads legen
//! 4. Netze auf die Pads schreiben
//! 5. Mit der vorhandenen Platine abgleichen: Position bleibt erhalten,
//!    neue Teile kommen unter die Platine, fehlende werden entfernt

use std::collections::BTreeMap;

use ecad_core::pinbelegung::{self, Belegung};
use ecad_core::{
    Artikel, Bauteil, Footprint, Laenge, Lage, PinDef, Platine, PlatinenTeil, Projekt, Punkt,
    SymbolArt, SymbolDef,
};

use crate::netze::netze_fuer;
use crate::standard::standard_footprint;

/// Was die Übernahme gemacht hat.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bericht {
    /// Neu auf die Platine gekommen
    pub neu: Vec<String>,
    /// Footprint hat sich geändert
    pub geaendert: Vec<String>,
    /// Nicht mehr im Schaltplan, von der Platine entfernt
    pub entfernt: Vec<String>,
    /// Kein Footprint gefunden (bleibt weg)
    pub ohne_footprint: Vec<String>,
    /// Kennzeichen → Standard-Footprint (bitte prüfen)
    pub standard: Vec<(String, String)>,
    /// Warnungen (Pin-Pad-Zuordnung, Pinfolge prüfen …)
    pub hinweise: Vec<String>,
    /// Anzahl Netze mit mindestens einem Pad
    pub netze: usize,
}

/// Ein Teil aus dem Schaltplan (alle Geräteteile zusammen).
struct SchaltplanTeil {
    kennzeichen: String,
    symbol: String,
    pins: Vec<PinDef>,
    artikel: Option<Artikel>,
}

/// Artikel eines Bauteils. Die Pin-Pad-Zuordnung zählt nach den Nummern im
/// Symbol: auf die eigenen Nummern umschreiben, das Pad bleibt dasselbe.
fn artikel_mit_nummern(b: &Bauteil) -> Option<Artikel> {
    let mut artikel = b.artikel.clone()?;
    let alt = artikel.pinbelegung.clone();
    for pin in b.anschluesse.keys() {
        artikel.pinbelegung.remove(pin);
    }
    for (pin, nummer) in &b.anschluesse {
        let pad = alt.get(pin).unwrap_or(pin).clone();
        artikel.pinbelegung.insert(nummer.clone(), pad);
    }
    Some(artikel)
}

/// Bauteile der gewählten Blätter, Reihenfolge wie im Plan.
fn teile_sammeln(projekt: &Projekt, platine: &Platine) -> Vec<SchaltplanTeil> {
    let mut liste: Vec<SchaltplanTeil> = Vec::new();
    for blatt in &projekt.blaetter {
        if !platine.blaetter.is_empty() && !platine.blaetter.contains(&blatt.id) {
            continue;
        }
        for b in &blatt.bauteile {
            let Some(s) = projekt.symbole.get(&b.symbol) else {
                continue;
            };
            // Unterbrechungspunkte, Grundriss-Symbole (einpolig) und Teile ohne Pins
            // kommen nicht auf die Platine
            let ohne_pads = s.art == SymbolArt::Unterbrechung || s.einpolig || s.pins.is_empty();
            if ohne_pads || b.kennzeichen.is_empty() {
                continue;
            }
            // Eigene Anschlussnummern gelten auch auf der Platine
            let pins: Vec<PinDef> = s
                .pins
                .iter()
                .map(|p| PinDef {
                    nummer: b.pin_nummer(p).to_string(),
                    ..p.clone()
                })
                .collect();
            let artikel = artikel_mit_nummern(b);
            match liste.iter_mut().find(|t| t.kennzeichen == b.kennzeichen) {
                Some(t) => {
                    for p in pins {
                        if !t.pins.iter().any(|x| x.nummer == p.nummer) {
                            t.pins.push(p);
                        }
                    }
                    if t.artikel.is_none() {
                        t.artikel = artikel;
                    }
                }
                None => liste.push(SchaltplanTeil {
                    kennzeichen: b.kennzeichen.clone(),
                    symbol: b.symbol.clone(),
                    pins,
                    artikel,
                }),
            }
        }
    }
    liste
}

/// Schaltplan auf die Platine übernehmen.
/// `bibliothek` liefert Footprints nach Name (Datenbank oder eingebaut).
pub fn uebernehmen(
    projekt: &mut Projekt,
    bibliothek: &dyn Fn(&str) -> Option<Footprint>,
) -> Bericht {
    let mut platine = projekt.platine.take().unwrap_or_default();
    let mut bericht = Bericht::default();
    let teile = teile_sammeln(projekt, &platine);

    // Footprint und Pin → Pad für jedes Teil
    let mut zuordnung: BTreeMap<String, (Footprint, Belegung)> = BTreeMap::new();
    for t in &teile {
        let aus_artikel = t.artikel.as_ref().filter(|a| !a.footprint.is_empty());
        let name = match aus_artikel {
            Some(a) => a.footprint.clone(),
            None => match standard_footprint(&t.symbol) {
                Some(f) => {
                    bericht
                        .standard
                        .push((t.kennzeichen.clone(), f.to_string()));
                    f.to_string()
                }
                None => {
                    bericht.ohne_footprint.push(t.kennzeichen.clone());
                    continue;
                }
            },
        };
        let Some(fp) = bibliothek(&name).or_else(|| platine.footprints.get(&name).cloned()) else {
            bericht.hinweise.push(format!(
                "{}: Footprint „{name}“ fehlt in der Bibliothek",
                t.kennzeichen
            ));
            bericht.ohne_footprint.push(t.kennzeichen.clone());
            continue;
        };
        // Ersatz-Symbol mit allen Pins (alle Geräteteile zusammen)
        let symbol = SymbolDef {
            name: t.symbol.clone(),
            kennbuchstabe: String::new(),
            art: SymbolArt::default(),
            pins: t.pins.clone(),
            grafik: Vec::new(),
            quelle: None,
            verbunden: Vec::new(),
            einpolig: false,
        };
        let belegung = match aus_artikel {
            Some(a) => a.pinbelegung.clone(),
            None => pinbelegung::vorschlag(&symbol, &fp),
        };
        let pruefung = pinbelegung::pruefen(&symbol, &fp, &belegung);
        if !pruefung.ist_ok() {
            let m = pruefung.meldungen().join("; ");
            bericht.hinweise.push(format!("{}: {m}", t.kennzeichen));
        }
        if fp.beschreibung.contains("Datenblatt") {
            bericht.hinweise.push(format!(
                "{}: Pinfolge von {} mit dem Datenblatt prüfen",
                t.kennzeichen, fp.name
            ));
        }
        zuordnung.insert(t.kennzeichen.clone(), (fp, belegung));
    }

    // Netze auf die Pads schreiben
    let mut pad_netze: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for netz in netze_fuer(projekt, &platine.blaetter) {
        let mut hat_pad = false;
        for a in &netz.anschluesse {
            if let Some((_, belegung)) = zuordnung.get(&a.kennzeichen) {
                let pad = pinbelegung::pad_fuer(&a.pin, belegung).to_string();
                pad_netze
                    .entry(a.kennzeichen.clone())
                    .or_default()
                    .insert(pad, netz.name.clone());
                hat_pad = true;
            }
        }
        if hat_pad {
            bericht.netze += 1;
        }
    }

    // Mit der vorhandenen Platine abgleichen
    let alt: Vec<PlatinenTeil> = std::mem::take(&mut platine.teile);
    let mut platz = Platzierer::neu(&platine, !alt.is_empty());
    platine.footprints.clear();
    for t in &teile {
        let Some((fp, _)) = zuordnung.get(&t.kennzeichen) else {
            continue;
        };
        let netze = pad_netze.remove(&t.kennzeichen).unwrap_or_default();
        let lage = match alt.iter().find(|a| a.kennzeichen == t.kennzeichen) {
            Some(a) => {
                if a.footprint != fp.name {
                    bericht.geaendert.push(t.kennzeichen.clone());
                }
                a.lage
            }
            None => {
                bericht.neu.push(t.kennzeichen.clone());
                platz.naechste(fp)
            }
        };
        let unten = alt
            .iter()
            .any(|a| a.kennzeichen == t.kennzeichen && a.unten);
        platine.teile.push(PlatinenTeil {
            kennzeichen: t.kennzeichen.clone(),
            footprint: fp.name.clone(),
            lage,
            unten,
            netze,
        });
        platine.footprints.insert(fp.name.clone(), fp.clone());
    }
    for a in &alt {
        if !platine.teile.iter().any(|t| t.kennzeichen == a.kennzeichen) {
            bericht.entfernt.push(a.kennzeichen.clone());
        }
    }
    projekt.platine = Some(platine);
    bericht
}

/// Setzt neue Teile in Reihen: auf die leere Platine, sonst darunter.
pub(crate) struct Platzierer {
    links: Laenge,
    rechts: Laenge,
    x: Laenge,
    y: Laenge,
    zeilen_hoehe: Laenge,
}

const ABSTAND: Laenge = Laenge(2_000_000); // 2 mm zwischen Teilen

impl Platzierer {
    pub(crate) fn neu(platine: &Platine, unter_platine: bool) -> Platzierer {
        let (a, b) = platine.umriss;
        let rand = Laenge::mm(5);
        Platzierer {
            links: a.x + rand,
            rechts: b.x - rand,
            x: a.x + rand,
            y: if unter_platine {
                b.y + Laenge::mm(10)
            } else {
                a.y + rand
            },
            zeilen_hoehe: Laenge::NULL,
        }
    }

    /// Lage für den nächsten Footprint (Mitte), auf 0,5 mm gerundet.
    pub(crate) fn naechste(&mut self, fp: &Footprint) -> Lage {
        let (c0, c1) = fp.courtyard;
        let breite = c1.x - c0.x;
        if self.x + breite > self.rechts && self.x > self.links {
            self.x = self.links;
            self.y = self.y + self.zeilen_hoehe + ABSTAND;
            self.zeilen_hoehe = Laenge::NULL;
        }
        let mitte = Punkt::neu(self.x - c0.x, self.y - c0.y).auf_raster(Laenge::mm_f(0.5));
        self.x = self.x + breite + ABSTAND;
        self.zeilen_hoehe = self.zeilen_hoehe.max(c1.y - c0.y);
        Lage::bei(mitte)
    }
}
