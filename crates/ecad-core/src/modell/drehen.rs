//! Bauteil drehen und spiegeln: Was wird aus den Leitungen daran?
//!
//! - Tauschen Anschlüsse nur die Plätze (halbe Drehung, Spiegeln), bleiben die
//!   Leitungen liegen. Sie hängen danach am anderen Anschluss ([`Getauscht`]).
//! - Sonst gehen sie mit, außen um das Symbol herum.
//! - Dabei darf nie etwas falsch verbunden aussehen oder sein. Geht es nicht
//!   anders, bleibt alles, wie es war ([`Fehler::LeitungImWeg`]).

use std::collections::BTreeMap;

use super::bauteile::vereinfachen;
use super::*;
use crate::geometrie::auf_strecke;

/// Leitungen, die jetzt an einem anderen Anschluss hängen: (vorher, jetzt).
pub type Getauscht = Vec<(String, String)>;

/// Kurz für eine Meldung: welche Anschlüsse getauscht haben, z. B. "1/5, 2/6".
pub fn getauscht_text(liste: &Getauscht) -> String {
    let mut paare: Vec<(&str, &str)> = Vec::new();
    for (a, b) in liste {
        if !paare.contains(&(b, a)) {
            paare.push((a, b));
        }
    }
    let paare: Vec<String> = paare.iter().map(|(a, b)| format!("{a}/{b}")).collect();
    paare.join(", ")
}

/// Ecken (min, max) eines Rechtecks.
type Kasten = (Punkt, Punkt);

/// Raster für Wege um das Symbol herum.
const RASTER: Laenge = Laenge(2_500_000);
/// So viel Luft bleibt dabei mindestens.
const LUFT: Punkt = Punkt::mm(1, 1);

impl Projekt {
    /// Bauteil um 90° weiterdrehen (gegen den Uhrzeigersinn).
    pub fn bauteil_drehen(&mut self, id: Id) -> Result<Getauscht, Fehler> {
        let gedreht = |mut lage: Lage, mal: usize| {
            for _ in 0..mal {
                lage.drehung = lage.drehung.weiter();
            }
            lage
        };
        let alt = self.bauteil_mut(id)?.lage;
        let ziel = gedreht(alt, 1);
        // Geht es so herum nicht: andersherum drehen. Bis zum Ziel fehlt dann eine
        // halbe Drehung, bei der die Anschlüsse nur die Plätze tauschen.
        self.lage_aendern(id, &[ziel])
            .or_else(|_| self.lage_aendern(id, &[gedreht(alt, 3), ziel]))
    }

    /// Bauteil spiegeln: `seitlich` = links/rechts tauschen, sonst oben/unten.
    pub fn bauteil_spiegeln(&mut self, id: Id, seitlich: bool) -> Result<Getauscht, Fehler> {
        let mut lage = self.bauteil_mut(id)?.lage;
        lage.spiegeln(seitlich);
        self.lage_aendern(id, &[lage])
    }

    /// Lage in einem oder mehreren Schritten ändern, Leitungen gehen mit.
    fn lage_aendern(&mut self, id: Id, schritte: &[Lage]) -> Result<Getauscht, Fehler> {
        let teil = self
            .bauteil_nach_id(id)
            .ok_or(Fehler::BauteilUnbekannt(id))?;
        let kennzeichen = teil.kennzeichen.clone();
        let nummern: Vec<String> = self.pins_von(teil).into_iter().map(Into::into).collect();
        let punkte = self.pin_punkte(id);
        let nr = self.blatt_index(id)?;
        let leitungen = &self.blaetter[nr].leitungen;
        let belegt: Vec<bool> = punkte
            .iter()
            .map(|p| leitungen.iter().any(|l| l.enden().contains(p)))
            .collect();
        if !belegt.contains(&true) {
            // Nichts angeschlossen: frei bewegen
            self.bauteil_mut(id)?.lage = schritte[schritte.len() - 1];
            return Ok(Getauscht::new());
        }
        let alt = self.blaetter[nr].clone();
        let mut vorher = self.zuordnung_mit(nr, id);
        // Leitungen von Anschluss i hängen jetzt an platz[i]
        let mut platz: Vec<usize> = (0..punkte.len()).collect();
        for lage in schritte {
            let von = self.pin_punkte(id);
            self.bauteil_mut(id)?.lage = *lage;
            let tausch = self.leitungen_umhaengen(id, &von, &self.pin_punkte(id))?;
            for p in &mut platz {
                *p = tausch[*p];
            }
        }
        // Getauschte Anschlüsse gehören jetzt zum Netz des Partners
        let eigen = |i: usize| (EIGEN.to_string(), nummern[i].clone());
        let netze: Vec<_> = (0..platz.len()).map(|i| vorher.remove(&eigen(i))).collect();
        for (i, netz) in netze.into_iter().enumerate() {
            if let Some(n) = netz {
                vorher.insert(eigen(platz[i]), n);
            }
        }
        let deckend = uebereinander(&self.blaetter[nr]) > uebereinander(&alt);
        if deckend || !gleich_verbunden(&vorher, &self.zuordnung_mit(nr, id)) {
            self.blaetter[nr] = alt;
            return Err(Fehler::LeitungImWeg(kennzeichen));
        }
        Ok((0..platz.len())
            .filter(|&i| belegt[i] && platz[i] != i)
            .map(|i| (nummern[i].clone(), nummern[platz[i]].clone()))
            .collect())
    }

    fn blatt_index(&self, teil: Id) -> Result<usize, Fehler> {
        self.blaetter
            .iter()
            .position(|b| b.bauteile.iter().any(|t| t.id == teil))
            .ok_or(Fehler::BauteilUnbekannt(teil))
    }

    /// Leitungen von den alten Anschluss-Punkten `von` zu den jetzigen `nach` bringen.
    /// Ergebnis: An welchem Anschluss hängen jetzt die Leitungen von Anschluss i?
    pub(super) fn leitungen_umhaengen(
        &mut self,
        id: Id,
        von: &[Punkt],
        nach: &[Punkt],
    ) -> Result<Vec<usize>, Fehler> {
        let nr = self.blatt_index(id)?;
        let eigene = self.pin_punkte(id);
        let tausch: Vec<Option<usize>> = (0..von.len())
            .map(|i| platz_getauscht(i, von, nach))
            .collect();
        let blatt = &self.blaetter[nr];
        // Liegt am alten Punkt auch ein fremder Pin, bleibt die Leitung bei ihm
        let fremd: Vec<Punkt> = blatt
            .bauteile
            .iter()
            .filter(|t| t.id != id)
            .flat_map(|t| self.pin_punkte_von(t))
            .collect();
        let ziel = |p: Punkt| {
            let i = (0..von.len()).find(|&i| von[i] == p && tausch[i].is_none())?;
            (!fremd.contains(&p)).then_some(nach[i])
        };
        // (Leitung, am Anfang?, neuer Anschluss). Erst sammeln, dann ändern
        let mut zuege = Vec::new();
        let mut fest = fremd.clone();
        for (l, leitung) in blatt.leitungen.iter().enumerate() {
            for (p, anfang) in leitung.enden().into_iter().zip([true, false]) {
                match ziel(p) {
                    Some(q) => zuege.push((l, anfang, q)),
                    None => fest.push(p),
                }
            }
        }
        let kasten = self.symbol_kasten(id);
        let mut ohne_laenge = Vec::new();
        for (l, anfang, q) in zuege {
            let leitung = &mut self.blaetter[nr].leitungen[l];
            if anfang {
                leitung.punkte.reverse();
            }
            leitung.punkte = weiterfuehren(&leitung.punkte, q, kasten, &eigene, &fest);
            if anfang {
                leitung.punkte.reverse();
            }
            // Nie weniger als 2 Punkte (sonst ist die Leitung kaputt)
            if leitung.punkte.len() == 1 {
                leitung.punkte.push(leitung.punkte[0]);
                ohne_laenge.push(leitung.id);
            }
        }
        for l in ohne_laenge {
            self.leitung_ohne_laenge_entfernen(nr, l);
        }
        let jetzt = tausch.into_iter().enumerate();
        Ok(jetzt.map(|(i, t)| t.unwrap_or(i)).collect())
    }

    /// Rechteck um Symbol und Anschlüsse auf dem Blatt.
    fn symbol_kasten(&self, id: Id) -> Kasten {
        let Some(t) = self.bauteil_nach_id(id) else {
            return Kasten::default();
        };
        let grafik = self.symbole.get(&t.symbol).map(|s| s.grafik.as_slice());
        let grafik = grafik.unwrap_or_default();
        let formen = grafik.iter().map(|f| f.platzieren(&t.lage).grenzen());
        let pins = self.pin_punkte_von(t).map(|p| (p, p));
        // Ohne Grafik ist ein Kasten mit 6 mm zu sehen
        let halb = if grafik.is_empty() { 3 } else { 0 };
        let halb = Punkt::mm(halb, halb);
        let mitte = (t.lage.position - halb, t.lage.position + halb);
        formen.chain(pins).fold(mitte, |(a, z), (b, c)| {
            (
                Punkt::neu(a.x.min(b.x), a.y.min(b.y)),
                Punkt::neu(z.x.max(c.x), z.y.max(c.y)),
            )
        })
    }

    /// Wie [`Self::zuordnung`], aber die Anschlüsse von `teil` stehen unter `EIGEN`.
    fn zuordnung_mit(&mut self, nr: usize, teil: Id) -> Zuordnung {
        // Eigener Name auf Zeit: Das Gerät kann mehrere Teile haben
        let tauschen = |p: &mut Projekt, name: String| {
            let t = p.blaetter[nr].bauteile.iter_mut().find(|t| t.id == teil);
            t.map(|t| std::mem::replace(&mut t.kennzeichen, name))
        };
        let name = tauschen(self, EIGEN.into());
        let z = self.zuordnung(nr);
        tauschen(self, name.unwrap_or_default());
        z
    }

    /// Welcher Anschluss gehört auf dem Blatt zu welchem Netz? Potenziale und
    /// Unterbrechungen stehen ohne Kennzeichen da.
    pub(super) fn zuordnung(&self, nr: usize) -> Zuordnung {
        let liste = crate::netzliste(self, self.blaetter[nr].id).unwrap_or_default();
        let mut z = Zuordnung::new();
        for (i, n) in liste.netze.iter().enumerate() {
            for a in &n.anschluesse {
                z.insert((a.kennzeichen.clone(), a.pin.clone()), i);
            }
            for name in n.namen() {
                z.insert((String::new(), name), i);
            }
        }
        let frei = liste.offene_pins.into_iter().chain(liste.ungenutzt);
        for (i, a) in frei.enumerate() {
            z.insert((a.kennzeichen, a.pin), liste.netze.len() + i);
        }
        z
    }
}

/// (Kennzeichen, Anschluss) → Nummer des Netzes
pub(super) type Zuordnung = BTreeMap<(String, String), usize>;

/// Kennzeichen für das bewegte Bauteil, kommt sonst nirgends vor.
const EIGEN: &str = "\u{1}";

/// Wie oft liegen Leitungen übereinander? Das sieht aus wie eine Verbindung.
pub(super) fn uebereinander(blatt: &Blatt) -> usize {
    let gruppen: Vec<Vec<_>> = blatt
        .leitungen
        .iter()
        .map(|l| l.strecken().collect())
        .collect();
    crate::strecken::ueberlappungen(&gruppen).len()
}

/// Ist noch alles so verbunden wie vorher? Es darf nichts dazukommen, und zwischen
/// den anderen Bauteilen darf nichts fehlen.
fn gleich_verbunden(vorher: &Zuordnung, nachher: &Zuordnung) -> bool {
    let mut andere = vorher.clone();
    andere.retain(|(kennzeichen, _), _| kennzeichen != EIGEN);
    verbunden_wie(nachher, vorher).is_none() && verbunden_wie(&andere, nachher).is_none()
}

/// Ist alles, was in `a` zusammen ist, auch in `b` zusammen? Sonst: ein Anschluss,
/// bei dem es nicht so ist. Was es in `b` nicht gibt, zählt nicht.
pub(super) fn verbunden_wie(a: &Zuordnung, b: &Zuordnung) -> Option<(String, String)> {
    let mut paare: BTreeMap<usize, usize> = BTreeMap::new();
    let anders = a.iter().find(|(name, netz)| {
        let Some(anderes) = b.get(*name) else {
            return false;
        };
        paare.entry(**netz).or_insert(*anderes) != anderes
    });
    anders.map(|(name, _)| name.clone())
}

/// Hängt an diesem Anschluss sonst nichts?
pub(super) fn allein(z: &Zuordnung, name: &(String, String)) -> bool {
    let netz = z.get(name);
    z.values().filter(|n| Some(*n) == netz).count() <= 1
}

/// Liegt am alten Platz von Anschluss `i` jetzt ein anderer, und dessen alter Platz
/// ist auch wieder besetzt, bis der Kreis zu ist? Dann haben sie nur getauscht.
fn platz_getauscht(i: usize, von: &[Punkt], nach: &[Punkt]) -> Option<usize> {
    let neuer = |p: Punkt| nach.iter().position(|n| *n == p);
    let erster = neuer(von[i])?;
    let mut j = erster;
    for _ in von {
        if von[j] == von[i] {
            return Some(erster);
        }
        j = neuer(von[j])?;
    }
    None
}

/// Leitung, deren Ende am alten Anschluss liegt, bis `ziel` weiterführen: kurz,
/// möglichst außen um das Symbol und nicht über andere Anschlüsse. `eigene` =
/// Anschlüsse des Bauteils, `fest` = fremde Anschlüsse und Enden von Leitungen.
fn weiterfuehren(
    punkte: &[Punkt],
    ziel: Punkt,
    kasten: Kasten,
    eigene: &[Punkt],
    fest: &[Punkt],
) -> Vec<Punkt> {
    let mit_luft = (kasten.0 - LUFT, kasten.1 + LUFT);
    let (min, max) = mit_luft;
    let a = punkte[punkte.len() - 1];
    // Linie außen am Kasten vorbei, auf dem Raster des Anschlusses
    let raus = |weit: Laenge| {
        let schritte = (weit.0 + RASTER.0 - 1).div_euclid(RASTER.0);
        Laenge(schritte * RASTER.0)
    };
    let (oben, unten) = (ziel.y - raus(ziel.y - min.y), ziel.y + raus(max.y - ziel.y));
    let (links, rechts) = (ziel.x - raus(ziel.x - min.x), ziel.x + raus(max.x - ziel.x));
    let p = Punkt::neu;
    let wege = [
        vec![p(ziel.x, a.y)],
        vec![p(a.x, ziel.y)],
        vec![p(a.x, oben), p(ziel.x, oben)],
        vec![p(a.x, unten), p(ziel.x, unten)],
        vec![p(links, a.y), p(links, ziel.y)],
        vec![p(rechts, a.y), p(rechts, ziel.y)],
    ];
    let auf = |weg: &[Punkt], q: Punkt| weg.windows(2).any(|w| auf_strecke(q, w[0], w[1]));
    let mut wege: Vec<Vec<Punkt>> = wege.iter().map(|weg| [punkte, weg].concat()).collect();
    // Liegt das Ziel schon auf der Leitung, reicht sie nur noch bis dorthin
    let strecke = |i: &usize| auf_strecke(ziel, punkte[*i], punkte[i + 1]);
    wege.extend(
        (0..punkte.len() - 1)
            .find(strecke)
            .map(|i| punkte[..=i].to_vec()),
    );
    wege.into_iter()
        .map(|mut weg| {
            weg.push(ziel);
            vereinfachen(&weg)
        })
        .min_by_key(|v| {
            // Berührt die Leitung etwas Neues, oder ginge ein Abzweig verloren?
            let eigene = eigene.iter().filter(|q| **q != ziel && auf(v, **q));
            let andere = fest.iter().filter(|q| auf(v, **q) != auf(punkte, **q));
            let stoert = eigene.count() + andere.count();
            // Durch das Symbol ist schlecht, dicht daran vorbei nicht so schön
            let umweg = |a, b| lang(a, b) + im_kasten(a, b, mit_luft) + 9 * im_kasten(a, b, kasten);
            let laenge: i64 = v.windows(2).map(|w| umweg(w[0], w[1])).sum();
            // Bei gleicher Länge gewinnt der Weg mit weniger Ecken
            (stoert, laenge, v.len())
        })
        .unwrap_or_default()
}

fn lang(a: Punkt, b: Punkt) -> i64 {
    (a.x.0 - b.x.0).abs() + (a.y.0 - b.y.0).abs()
}

/// Wie viel der Strecke (senkrecht oder waagerecht) läuft im Kasten? Sein Rand
/// zählt nicht mit.
fn im_kasten(a: Punkt, b: Punkt, (min, max): Kasten) -> i64 {
    let laenge = |a: Laenge, b: Laenge, min: Laenge, max: Laenge| {
        (a.max(b).min(max).0 - a.min(b).max(min).0).max(0)
    };
    if a.x == b.x && min.x < a.x && a.x < max.x {
        laenge(a.y, b.y, min.y, max.y)
    } else if a.y == b.y && min.y < a.y && a.y < max.y {
        laenge(a.x, b.x, min.x, max.x)
    } else {
        0
    }
}

#[cfg(test)]
#[path = "tests_drehen.rs"]
mod tests;
