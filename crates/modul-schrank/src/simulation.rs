//! Plan durchklicken: Taster drücken, Schütze ziehen an, Lampen gehen an.
//!
//! ```text
//!  Kontakte + Schalter ──▶ verbundene Netze ──▶ Verbraucher an? ──▶ Spulen
//!        ▲                                                            │
//!        └──────────────── wiederholen, bis nichts mehr kippt ────────┘
//! ```
//!
//! Nur ein Lernwerkzeug und stark vereinfacht: keine Ströme, keine Reihenschaltung
//! von Lampen, SPS-Ausgänge schalten nicht. Ersetzt keine Prüfung!

mod symbole;

use std::collections::{BTreeMap, BTreeSet};

use ecad_core::schnell::SchnellMap;
use ecad_core::{Geraete, Id, Netzliste, Projekt, SymbolArt};

pub use symbole::geraet_bei;
use symbole::{ist_schalter, leitet_immer, stellungen, verbraucher, zweite_wippe};

/// So lange braucht ein Zeitrelais, bis seine Kontakte schalten.
pub const ZEIT_SEKUNDEN: f64 = 3.0;

/// Was gerade gedrückt, ausgeschaltet oder angezogen ist.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Zustand {
    /// Betätigte Taster und Endschalter (Kennzeichen)
    pub betaetigt: BTreeSet<String>,
    /// Ausgeschaltete Sicherungen, Schutzschalter, Hauptschalter
    pub aus: BTreeSet<String>,
    /// Angezogene Spulen und seit wie vielen Sekunden
    pub angezogen: BTreeMap<String, f64>,
}

/// Spannung auf einer Leitung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spannung {
    /// L1–L3, 24V+ …
    Aktiv,
    /// N, 24V-
    Rueckleiter,
    /// PE
    Schutzleiter,
}

/// Ergebnis für die Anzeige.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bild {
    pub leitungen: SchnellMap<Id, Spannung>,
    /// Eingeschaltete Verbraucher: Bauteil → Text ("an", "läuft rechts herum" …)
    pub an: BTreeMap<Id, String>,
    /// Geschlossene Kontakte und eingeschaltete Schalter
    pub geschlossen: BTreeSet<Id>,
    /// Warnungen, z. B. Kurzschluss in dieser Schaltstellung
    pub warnungen: Vec<String>,
    /// Ein Zeitrelais läuft noch
    pub zeit_laeuft: bool,
}

/// Lässt sich das Gerät anklicken? Schalter bleiben, Taster federn zurück.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bedienung {
    /// Nur solange gedrückt
    Taster,
    /// Bleibt stehen (Not-Halt, Endschalter, Überlast)
    Rastend,
    /// Sicherung, Schutzschalter, Hauptschalter
    Schalter,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Antrieb {
    Hand(Bedienung),
    Schalter,
    Spule { verzoegert: bool },
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum LastArt {
    Spule,
    /// Text, wenn Spannung da ist
    Einfach(&'static str),
    /// Pins 0–2 = U1 V1 W1, 3–5 = U2 V2 W2 (falls vorhanden)
    Motor,
}

struct Kontakt {
    teil: Id,
    geraet: usize,
    oeffner: bool,
    paare: Vec<(usize, usize)>,
    /// Geschlossen als "betätigt" anzeigen? (Umschalter sind in Ruhe auch verbunden)
    zeigen: bool,
}

struct Last {
    teil: Id,
    geraet: usize,
    art: LastArt,
    knoten: Vec<Option<usize>>,
}

/// Vorbereitete Schaltung (einmal je Plan rechnen, dann schnell durchklicken).
pub struct Schaltung {
    /// Potenzial je Knoten
    quellen: Vec<Option<String>>,
    /// Knoten je Leitung
    leitungen: Vec<(Id, usize)>,
    /// Immer verbunden: Klemmen, Überlastrelais, Umrichter
    fest: Vec<(usize, usize)>,
    kontakte: Vec<Kontakt>,
    lasten: Vec<Last>,
    geraete: Vec<(String, Antrieb)>,
    /// Teil im Stromlaufplan → das gleiche Gerät im Grundriss
    grundriss: Vec<(Id, Id)>,
}

/// Einfaches Union-Find.
fn wurzel(v: &mut [usize], mut i: usize) -> usize {
    while v[i] != i {
        v[i] = v[v[i]];
        i = v[i];
    }
    i
}

/// (System, aktiv?) eines Potenzials, z. B. "L1" → Netz, aktiv.
fn system(p: &str) -> (u8, Option<bool>) {
    match p {
        "L" | "L1" | "L2" | "L3" => (0, Some(true)),
        "N" => (0, Some(false)),
        "PE" | "PEN" => (1, None),
        "M" | "GND" | "0V" => (2, Some(false)),
        p if p.ends_with('+') || p.starts_with('+') => (2, Some(true)),
        p if p.ends_with('-') => (2, Some(false)),
        _ => (3, None),
    }
}

impl Schaltung {
    pub fn neu(projekt: &Projekt, netze: &[Netzliste]) -> Schaltung {
        // Knoten: gleiche Namen (Potenzial, Unterbrechung) sind über Blätter eins
        let mut namen: SchnellMap<String, usize> = SchnellMap::default();
        let mut quellen: Vec<Option<String>> = Vec::new();
        let mut fest = Vec::new();
        let mut s = Schaltung {
            quellen: Vec::new(),
            leitungen: Vec::new(),
            fest: Vec::new(),
            kontakte: Vec::new(),
            lasten: Vec::new(),
            geraete: Vec::new(),
            grundriss: Vec::new(),
        };
        let teile = || projekt.blaetter.iter().flat_map(|b| &b.bauteile);
        let art = |t: &ecad_core::Bauteil| {
            let s = projekt.symbole.get(&t.symbol);
            s.map(|s| s.art).unwrap_or_default()
        };
        let mut nummer: SchnellMap<String, usize> = SchnellMap::default();
        for t in teile() {
            let neu = match art(t) {
                SymbolArt::Spule => Antrieb::Spule {
                    verzoegert: t.symbol == "zeitrelais",
                },
                _ if ist_schalter(&t.symbol) => Antrieb::Schalter,
                a if a.ist_kontakt() && t.symbol.starts_with("taster") => {
                    Antrieb::Hand(Bedienung::Taster)
                }
                a if a.ist_kontakt() => Antrieb::Hand(Bedienung::Rastend),
                SymbolArt::Allgemein => Antrieb::Hand(Bedienung::Rastend),
                _ => continue,
            };
            let i = *nummer.entry(t.kennzeichen.clone()).or_insert_with(|| {
                s.geraete.push((t.kennzeichen.clone(), neu));
                s.geraete.len() - 1
            });
            // Spule vor Schalter vor Hand: bestimmt, wer die Kontakte bewegt
            let rang = |a: &Antrieb| match a {
                Antrieb::Spule { .. } => 3,
                Antrieb::Schalter => 2,
                Antrieb::Hand(Bedienung::Taster) => 1,
                Antrieb::Hand(_) => 0,
            };
            if rang(&neu) > rang(&s.geraete[i].1) {
                s.geraete[i].1 = neu;
            }
            if stellungen(&t.symbol).iter().any(|x| x.zweite) {
                nummer
                    .entry(zweite_wippe(&t.kennzeichen))
                    .or_insert_with_key(|name| {
                        s.geraete.push((name.clone(), neu));
                        s.geraete.len() - 1
                    });
            }
        }
        for (blatt, liste) in projekt.blaetter.iter().zip(netze) {
            let mut pins: SchnellMap<(&str, &str), usize> = SchnellMap::default();
            for n in &liste.netze {
                let k = quellen.len();
                quellen.push(n.potenziale.first().cloned());
                // Zwei Potenziale in einem Netz: eigener Knoten je Potenzial, verbunden
                for p in n.potenziale.iter().skip(1) {
                    fest.push((k, quellen.len()));
                    namen
                        .entry(p.clone())
                        .and_modify(|x| fest.push((*x, quellen.len())))
                        .or_insert(quellen.len());
                    quellen.push(Some(p.clone()));
                }
                let erste = n.potenziale.first().into_iter();
                for name in erste.chain(&n.unterbrechungen) {
                    let alt = *namen.entry(name.clone()).or_insert(k);
                    if alt != k {
                        fest.push((alt, k));
                    }
                }
                s.leitungen.extend(n.leitungen.iter().map(|l| (*l, k)));
                pins.extend(
                    n.anschluesse
                        .iter()
                        .map(|a| ((a.kennzeichen.as_str(), a.pin.as_str()), k)),
                );
            }
            for t in &blatt.bauteile {
                let k: Vec<Option<usize>> = projekt
                    .pins_von(t)
                    .iter()
                    .map(|p| pins.get(&(t.kennzeichen.as_str(), *p)).copied())
                    .collect();
                // Der erste Anschluss je Kontakt mit dem an `platz`
                let verbunden = |je: usize, platz: usize| -> Vec<(usize, usize)> {
                    let kontakte = k.chunks(je);
                    kontakte
                        .filter_map(|c| Some(((*c.first()?)?, (*c.get(platz)?)?)))
                        .collect()
                };
                let paare = || verbunden(2, 1);
                let geraet = nummer.get(&t.kennzeichen).copied();
                match (art(t), t.symbol.as_str(), geraet) {
                    (SymbolArt::Klemme, _, _) => fest.extend(paare()),
                    (_, sym, _) if leitet_immer(sym) => fest.extend(paare()),
                    (SymbolArt::Wechsler, _, Some(geraet)) => {
                        // In Ruhe 11-12, betätigt 11-14
                        s.kontakte.extend([1, 2].map(|platz| Kontakt {
                            teil: t.id,
                            geraet,
                            oeffner: platz == 1,
                            paare: verbunden(3, platz),
                            zeigen: platz == 2,
                        }));
                    }
                    (a, sym, Some(geraet)) if a.ist_kontakt() || ist_schalter(sym) => {
                        s.kontakte.push(Kontakt {
                            teil: t.id,
                            geraet,
                            oeffner: a == SymbolArt::Oeffner,
                            paare: paare(),
                            zeigen: true,
                        });
                    }
                    (SymbolArt::Spule, _, Some(geraet)) => s.lasten.push(Last {
                        teil: t.id,
                        geraet,
                        art: LastArt::Spule,
                        knoten: k,
                    }),
                    (_, "motor" | "motor_6", Some(geraet)) => {
                        // Reihenfolge im Symbol: U1 V1 W1, dann W2 U2 V2
                        let alle = [0, 1, 2, 4, 5, 3];
                        let anzahl = if t.symbol == "motor" { 3 } else { 6 };
                        let knoten = alle[..anzahl].iter();
                        let knoten = knoten.map(|i| k.get(*i).copied().flatten()).collect();
                        s.lasten.push(Last {
                            teil: t.id,
                            geraet,
                            art: LastArt::Motor,
                            knoten,
                        });
                    }
                    (_, sym, Some(geraet)) => {
                        if let Some((text, anschluesse)) = verbraucher(sym) {
                            s.lasten.push(Last {
                                teil: t.id,
                                geraet,
                                art: LastArt::Einfach(text),
                                knoten: anschluesse.map(|i| k.get(i).copied().flatten()).into(),
                            });
                        }
                        for st in stellungen(sym) {
                            let zweite = nummer.get(&zweite_wippe(&t.kennzeichen));
                            let knoten = |i: usize| k.get(i).copied().flatten();
                            s.kontakte.push(Kontakt {
                                teil: t.id,
                                geraet: zweite.copied().filter(|_| st.zweite).unwrap_or(geraet),
                                oeffner: !st.betaetigt,
                                paare: knoten(st.paar.0)
                                    .zip(knoten(st.paar.1))
                                    .into_iter()
                                    .collect(),
                                zeigen: st.betaetigt,
                            });
                        }
                    }
                    _ => {}
                }
            }
        }
        // Der Grundriss zeigt mit, was im Stromlaufplan passiert
        let geraete = Geraete::neu(projekt);
        let teile = s.kontakte.iter().map(|k| k.teil);
        for id in teile.chain(s.lasten.iter().map(|l| l.teil)) {
            let dort = geraete.gegenstuecke(id).iter();
            s.grundriss.extend(dort.map(|(_, t)| (id, t.id)));
        }
        s.quellen = quellen;
        s.fest = fest;
        s
    }

    /// Alle Geräte, die man von Hand bedienen kann.
    pub fn bedienbar(&self) -> BTreeMap<&str, Bedienung> {
        let namen = self.geraete.iter().map(|(name, _)| name.as_str());
        namen
            .filter_map(|n| Some((n, self.bedienung(n)?)))
            .collect()
    }

    /// Wie bedient man dieses Gerät? `None` = nicht von Hand.
    pub fn bedienung(&self, kennzeichen: &str) -> Option<Bedienung> {
        let i = self.geraete.iter().position(|(k, _)| k == kennzeichen)?;
        if !self.kontakte.iter().any(|k| k.geraet == i) {
            return None;
        }
        match self.geraete[i].1 {
            Antrieb::Hand(b) => Some(b),
            Antrieb::Schalter => Some(Bedienung::Schalter),
            Antrieb::Spule { .. } => None,
        }
    }

    fn betaetigt(&self, geraet: usize, z: &Zustand) -> bool {
        let (name, antrieb) = &self.geraete[geraet];
        match antrieb {
            Antrieb::Hand(_) => z.betaetigt.contains(name),
            Antrieb::Schalter => !z.aus.contains(name),
            Antrieb::Spule { verzoegert } => match z.angezogen.get(name) {
                Some(t) => !verzoegert || *t >= ZEIT_SEKUNDEN,
                None => false,
            },
        }
    }

    /// Neuen Zustand ausrechnen. `sekunden` = vergangene Zeit seit dem letzten Mal.
    pub fn rechnen(&self, z: &mut Zustand, sekunden: f64) -> Bild {
        z.angezogen.values_mut().for_each(|t| *t += sekunden);
        for _ in 0..50 {
            let bild = self.stand(z);
            let neu: BTreeMap<String, f64> = self
                .lasten
                .iter()
                .filter(|l| l.art == LastArt::Spule && bild.an.contains_key(&l.teil))
                .map(|l| {
                    let name = &self.geraete[l.geraet].0;
                    (name.clone(), z.angezogen.get(name).copied().unwrap_or(0.0))
                })
                .collect();
            if neu == z.angezogen {
                return bild;
            }
            z.angezogen = neu;
        }
        let mut bild = self.stand(z);
        bild.warnungen
            .push("Schaltung flattert: Ein Schütz schaltet sich selbst immer wieder um.".into());
        bild
    }

    /// Spannungen und Verbraucher bei festen Schaltstellungen.
    fn stand(&self, z: &Zustand) -> Bild {
        let mut v: Vec<usize> = (0..self.quellen.len()).collect();
        let mut verbinden = |a: usize, b: usize| {
            let (a, b) = (wurzel(&mut v, a), wurzel(&mut v, b));
            v[a] = b;
        };
        let mut bild = Bild::default();
        self.fest.iter().for_each(|(a, b)| verbinden(*a, *b));
        for k in &self.kontakte {
            if self.betaetigt(k.geraet, z) != k.oeffner {
                if k.zeigen {
                    bild.geschlossen.insert(k.teil);
                }
                k.paare.iter().for_each(|(a, b)| verbinden(*a, *b));
            }
        }
        let gruppe: Vec<usize> = (0..v.len()).map(|i| wurzel(&mut v, i)).collect();
        let mut potenziale: Vec<BTreeSet<&str>> = vec![BTreeSet::new(); gruppe.len()];
        for (i, q) in self.quellen.iter().enumerate() {
            if let Some(q) = q {
                potenziale[gruppe[i]].insert(q);
            }
        }
        for p in potenziale.iter().filter(|p| p.len() > 1) {
            if p.iter().any(|p| system(p).1 == Some(true)) {
                let namen: Vec<&str> = p.iter().copied().collect();
                let text = format!("Kurzschluss in dieser Stellung: {}", namen.join(" + "));
                bild.warnungen.push(text);
            }
        }
        let pot = |k: Option<usize>| k.and_then(|k| potenziale[gruppe[k]].first().copied());
        for (id, k) in &self.leitungen {
            let p = &potenziale[gruppe[*k]];
            let art = if p.iter().any(|p| system(p).1 == Some(true)) {
                Spannung::Aktiv
            } else if p.iter().any(|p| system(p).1 == Some(false)) {
                Spannung::Rueckleiter
            } else if !p.is_empty() {
                Spannung::Schutzleiter
            } else {
                continue;
            };
            bild.leitungen.insert(*id, art);
        }
        for l in &self.lasten {
            let [a, b] = [0, 1].map(|i| pot(l.knoten.get(i).copied().flatten()));
            let text = match l.art {
                LastArt::Motor => motor(&l.knoten, &gruppe, &pot),
                LastArt::Einfach(text) => an(a, b).then(|| text.to_string()),
                LastArt::Spule => an(a, b).then(|| "an".to_string()),
            };
            if let Some(t) = text {
                bild.an.insert(l.teil, t);
            }
        }
        for (teil, grundriss) in &self.grundriss {
            if let Some(text) = bild.an.get(teil).cloned() {
                bild.an.insert(*grundriss, text);
            }
            if bild.geschlossen.contains(teil) {
                bild.geschlossen.insert(*grundriss);
            }
        }
        bild.zeit_laeuft = z.angezogen.iter().any(|(k, t)| {
            let mut g = self.geraete.iter();
            *t < ZEIT_SEKUNDEN
                && g.any(|(n, a)| n == k && *a == Antrieb::Spule { verzoegert: true })
        });
        bild
    }
}

/// Liegt zwischen zwei Potenzialen Spannung?
fn an(a: Option<&str>, b: Option<&str>) -> bool {
    let (Some(a), Some(b)) = (a, b) else {
        return false;
    };
    let ((sa, wa), (sb, wb)) = (system(a), system(b));
    a != b && sa == sb && (wa == Some(true) || wb == Some(true))
}

/// Läuft der Motor, und wie herum? Bei sechs Klemmen auch: Stern oder Dreieck.
fn motor<'a>(
    k: &[Option<usize>],
    gruppe: &[usize],
    pot: &dyn Fn(Option<usize>) -> Option<&'a str>,
) -> Option<String> {
    let phasen = [pot(k[0])?, pot(k[1])?, pot(k[2])?];
    let richtung = match phasen {
        ["L1", "L2", "L3"] | ["L2", "L3", "L1"] | ["L3", "L1", "L2"] => "rechts",
        ["L1", "L3", "L2"] | ["L3", "L2", "L1"] | ["L2", "L1", "L3"] => "links",
        _ => return None,
    };
    if k.len() < 6 {
        return Some(format!("läuft {richtung} herum"));
    }
    let g = |i: usize| k[i].map(|k| gruppe[k]);
    let stern = g(3).is_some() && g(3) == g(4) && g(4) == g(5) && pot(k[3]).is_none();
    let strang = |a: usize, b: usize| {
        let ende = pot(k[b]);
        ende.is_some_and(|p| p != phasen[a] && phasen.contains(&p))
    };
    let enden = [pot(k[3]), pot(k[4]), pot(k[5])];
    let verschieden = enden[0] != enden[1] && enden[1] != enden[2] && enden[0] != enden[2];
    if stern {
        Some(format!("läuft {richtung} herum, Stern"))
    } else if strang(0, 3) && strang(1, 4) && strang(2, 5) && verschieden {
        Some(format!("läuft {richtung} herum, Dreieck"))
    } else {
        None
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_geraete;
#[cfg(test)]
mod tests_haus;
