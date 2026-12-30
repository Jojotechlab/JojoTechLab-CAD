//! Teilplan: ein Stück Schaltplan zum Kopieren, Einfügen und als Makro.
//!
//! ```text
//!  Blatt ──(Auswahl)──▶ Teilplan ──(einfügen)──▶ Blatt, neue Kennzeichen
//! ```
//!
//! Beim Einfügen bekommen Geräte freie Kennzeichen. Teile, die vorher
//! zusammengehörten (Spule und Kontakt von -K1), gehören auch danach zusammen.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::geometrie::{Laenge, Lage, Punkt};
use crate::modell::{Bauteil, Fehler, Id, Leitung, Projekt, SymbolArt, SymbolDef, geraet_von};
use crate::potenziale::{Potenzial, Schiene};
use crate::texte::Textfeld;

/// Ein Stück Plan. Koordinaten sind relativ zu `anker` des Originals.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Teilplan {
    pub bauteile: Vec<Bauteil>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub leitungen: Vec<Leitung>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub texte: Vec<Textfeld>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub schienen: Vec<Schiene>,
    /// Ausgeschnitten: Kennzeichen beim Einfügen behalten, wenn ihre Anschlüsse
    /// noch frei sind (Spule bleibt auf Blatt 1, Kontakt zieht auf Blatt 2 um).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ausgeschnitten: bool,
    /// Benutzte Symbole (fehlen im Ziel-Projekt vielleicht)
    pub symbole: BTreeMap<String, SymbolDef>,
}

impl Teilplan {
    pub fn ist_leer(&self) -> bool {
        self.bauteile.is_empty()
            && self.leitungen.is_empty()
            && self.texte.is_empty()
            && self.schienen.is_empty()
    }

    /// Alles um `d` verschieben.
    fn verschieben(&mut self, d: Punkt) {
        for t in &mut self.bauteile {
            t.lage.position = t.lage.position + d;
        }
        for p in self.leitungen.iter_mut().flat_map(|l| &mut l.punkte) {
            *p = *p + d;
        }
        for t in &mut self.texte {
            t.position = t.position + d;
        }
        for s in &mut self.schienen {
            schiene_schieben(s, d);
        }
    }

    /// Linke obere Ecke aller Teile.
    fn ecke(&self) -> Option<Punkt> {
        let teile = self.bauteile.iter().map(|t| t.lage.position);
        let leitungen = self.leitungen.iter().flat_map(|l| l.punkte.iter().copied());
        let texte = self.texte.iter().map(|t| t.position);
        let schienen = self.schienen.iter().map(|s| s.strecke().0);
        teile
            .chain(leitungen)
            .chain(texte)
            .chain(schienen)
            .reduce(|a, b| Punkt::neu(a.x.min(b.x), a.y.min(b.y)))
    }
}

fn schiene_schieben(s: &mut Schiene, d: Punkt) {
    s.y = s.y + d.y;
    s.von = s.von + d.x;
    s.bis = s.bis + d.x;
}

/// Kennzeichen zerlegen: "=A1+S1-K3:5" → ("=A1+S1-", "K", ":5"). `None` ohne Nummer.
fn zerlegen(k: &str) -> Option<(&str, &str, &str)> {
    let geraet_ende = k.find(':').unwrap_or(k.len());
    let (geraet, rest) = k.split_at(geraet_ende);
    let start = geraet.rfind('-')? + 1;
    let (vorne, name) = geraet.split_at(start);
    let buchstaben = name.trim_end_matches(|c: char| c.is_ascii_digit());
    (buchstaben.len() < name.len()).then_some((vorne, buchstaben, rest))
}

impl Projekt {
    /// Ausgewählte Teile eines Blatts kopieren. Der Anker ist die linke obere
    /// Ecke, auf `raster` gelegt: so bleibt beim Einfügen alles im Raster.
    pub fn teilplan(&self, blatt: Id, ids: &BTreeSet<Id>, raster: Laenge) -> Teilplan {
        let Some(b) = self.blatt(blatt) else {
            return Teilplan::default();
        };
        let mut t = Teilplan {
            bauteile: b
                .bauteile
                .iter()
                .filter(|t| ids.contains(&t.id))
                .cloned()
                .collect(),
            leitungen: b
                .leitungen
                .iter()
                .filter(|l| ids.contains(&l.id))
                .cloned()
                .collect(),
            texte: b
                .texte
                .iter()
                .filter(|t| ids.contains(&t.id))
                .cloned()
                .collect(),
            schienen: b
                .schienen
                .iter()
                .filter(|s| ids.contains(&s.id))
                .cloned()
                .collect(),
            ausgeschnitten: false,
            symbole: BTreeMap::new(),
        };
        for teil in &t.bauteile {
            if let Some(s) = self.symbole.get(&teil.symbol) {
                t.symbole.insert(s.name.clone(), s.clone());
            }
        }
        if let Some(e) = t.ecke() {
            let a = e.auf_raster(raster);
            t.verschieben(Punkt::neu(Laenge(-a.x.0), Laenge(-a.y.0)));
        }
        t
    }

    /// Teilplan einfügen, Anker bei `position`. Gibt die neuen Ids zurück.
    /// Bei einem Fehler bleibt das Projekt, wie es war.
    pub fn teilplan_einfuegen(
        &mut self,
        blatt: Id,
        teil: &Teilplan,
        position: Punkt,
    ) -> Result<BTreeSet<Id>, Fehler> {
        let mut neu = self.clone();
        let ids = neu.einfuegen(blatt, teil, position)?;
        *self = neu;
        Ok(ids)
    }

    fn einfuegen(
        &mut self,
        blatt: Id,
        teil: &Teilplan,
        position: Punkt,
    ) -> Result<BTreeSet<Id>, Fehler> {
        for (name, s) in &teil.symbole {
            // Gleicher Name im Projekt: das Symbol vom Projekt gilt
            if !self.symbole.contains_key(name) {
                self.symbol_hinzufuegen(s.clone())?;
            }
        }
        let mut stueck = teil.clone();
        stueck.verschieben(position);
        let namen = self.neue_namen(&stueck);
        let mut ids = BTreeSet::new();
        for t in stueck.bauteile {
            let kennzeichen = neues_kennzeichen(&t.kennzeichen, &namen);
            // Erst unter freiem Namen setzen: Das Symbol kann Nummern haben, die an
            // diesem Bauteil anders heißen (13/14 → 23/24)
            let frei = format!("\u{0}{}", self.naechste_id);
            let id = self.bauteil_setzen(blatt, &t.symbol, frei, t.lage)?;
            let kreis = t.stromkreis.filter(|k| self.stromkreis(k).is_some());
            let b = self
                .blaetter
                .iter_mut()
                .flat_map(|b| &mut b.bauteile)
                .find(|b| b.id == id)
                .ok_or(Fehler::BauteilUnbekannt(id))?;
            b.kennzeichen = kennzeichen;
            b.artikel = t.artikel;
            b.stromkreis = kreis;
            b.anschluesse = t.anschluesse;
            b.funktion = t.funktion;
            b.daten = t.daten;
            b.anhaenge = t.anhaenge;
            ids.insert(id);
        }
        for l in stueck.leitungen {
            let id = self.leitung_ziehen(blatt, &l.punkte)?;
            let ziel = self.leitung_mut(id)?;
            // Die Nummer gehört zum alten Netz, Farbe und Querschnitt bleiben
            ziel.farbe = l.farbe;
            ziel.querschnitt = l.querschnitt;
            ids.insert(id);
        }
        for t in stueck.texte {
            let text = umbenennen(&t.text, &namen);
            ids.insert(self.text_setzen(blatt, t.position, text, t.hoehe)?);
        }
        for s in stueck.schienen {
            if self.potenzial(&s.potenzial).is_none() {
                // Potenzial aus einem anderen Projekt: Standardfarbe
                let fertige = Potenzial::standard().into_iter();
                let fertig = { fertige }.find(|p| p.name == s.potenzial);
                let ersatz =
                    || Potenzial::neu(&s.potenzial, crate::Art::Sonstiges, crate::Farbe(0, 0, 0));
                self.potenziale.push(fertig.unwrap_or_else(ersatz));
            }
            let id = self.schiene_setzen(blatt, &s.potenzial, s.y)?;
            let blaetter = self.blaetter.iter_mut().flat_map(|b| &mut b.schienen);
            for neu in { blaetter }.filter(|x| x.id == id) {
                (neu.von, neu.bis) = (s.von, s.bis);
            }
            ids.insert(id);
        }
        match self.pruefen().into_iter().next() {
            Some(f) => Err(f),
            None => Ok(ids),
        }
    }

    /// Altes Gerät → freies Kennzeichen, z. B. "-K1" → "-K4".
    pub(crate) fn neue_namen(&self, teil: &Teilplan) -> BTreeMap<String, String> {
        let geraet = |k: &str| geraet_von(k).to_string();
        let mut vergeben: BTreeSet<String> = self
            .blaetter
            .iter()
            .flat_map(|b| &b.bauteile)
            .map(|t| geraet(&t.kennzeichen))
            .collect();
        let mut namen = BTreeMap::new();
        for t in &teil.bauteile {
            let alt = geraet(&t.kennzeichen);
            let art = teil.symbole.get(&t.symbol).map(|s| s.art);
            // Unterbrechungspunkte verbinden über ihren Namen: Name bleibt
            if namen.contains_key(&alt) || art == Some(SymbolArt::Unterbrechung) {
                continue;
            }
            let neu = match zerlegen(&alt) {
                _ if !vergeben.contains(&alt) || self.passt_dazu(teil, &alt) => alt.clone(),
                Some((vorne, buchstaben, _)) => (1..)
                    .map(|n| format!("{vorne}{buchstaben}{n}"))
                    .find(|k| !vergeben.contains(k))
                    .expect("es gibt immer eine freie Nummer"),
                None => (2..)
                    .map(|n| format!("{alt}{n}"))
                    .find(|k| !vergeben.contains(k))
                    .expect("es gibt immer eine freie Nummer"),
            };
            vergeben.insert(neu.clone());
            namen.insert(alt, neu);
        }
        namen
    }

    /// Ausgeschnittenes Gerät: Sind seine Anschlüsse am Gerät im Plan noch frei?
    fn passt_dazu(&self, teil: &Teilplan, geraet: &str) -> bool {
        if !teil.ausgeschnitten {
            return false;
        }
        let gehoert = |t: &&Bauteil| geraet_von(&t.kennzeichen) == geraet;
        let klemme = |k: &str| k.contains(':');
        let im_plan: Vec<&Bauteil> = self.alle_bauteile().filter(gehoert).collect();
        // Grundriss (einpolig) und Stromlaufplan haben eigene Anschlüsse
        let belegt: BTreeSet<(bool, &str)> = im_plan
            .iter()
            .flat_map(|t| {
                self.pins_von(t)
                    .into_iter()
                    .map(|p| (self.ist_einpolig(t), p))
            })
            .collect();
        teil.bauteile.iter().filter(gehoert).all(|t| {
            if klemme(&t.kennzeichen) {
                return !im_plan.iter().any(|x| x.kennzeichen == t.kennzeichen);
            }
            let Some(s) = teil.symbole.get(&t.symbol) else {
                return true;
            };
            let mut pins = s.pins.iter();
            !pins.any(|p| belegt.contains(&(s.einpolig, t.pin_nummer(p))))
        })
    }

    fn alle_bauteile(&self) -> impl Iterator<Item = &Bauteil> {
        self.blaetter.iter().flat_map(|b| &b.bauteile)
    }

    /// Alles, was ganz im Rechteck (zwei Ecken) liegt.
    pub fn im_rechteck(&self, blatt: Id, a: Punkt, b: Punkt) -> BTreeSet<Id> {
        let r = crate::Rechteck {
            min: Punkt::neu(a.x.min(b.x), a.y.min(b.y)),
            max: Punkt::neu(a.x.max(b.x), a.y.max(b.y)),
        };
        let Some(b) = self.blatt(blatt) else {
            return BTreeSet::new();
        };
        let teile = b
            .bauteile
            .iter()
            .filter(|t| r.enthaelt(t.lage.position))
            .map(|t| t.id);
        let leitungen = b
            .leitungen
            .iter()
            .filter(|l| l.punkte.iter().all(|p| r.enthaelt(*p)))
            .map(|l| l.id);
        let texte = b
            .texte
            .iter()
            .filter(|t| r.enthaelt(t.position))
            .map(|t| t.id);
        let schienen = b.schienen.iter().filter(|s| {
            let (a, z) = s.strecke();
            r.enthaelt(a) && r.enthaelt(z)
        });
        let schienen = schienen.map(|s| s.id);
        teile
            .chain(leitungen)
            .chain(texte)
            .chain(schienen)
            .collect()
    }

    /// Mehrere Teile gemeinsam schieben. Leitungen, die nur mit einem Ende an der
    /// Gruppe hängen, gehen dort mit und bleiben am anderen Ende fest.
    pub fn gruppe_schieben(&mut self, blatt: Id, ids: &BTreeSet<Id>, d: Punkt) {
        if d == Punkt::default() {
            return;
        }
        let Some(b) = self.blatt(blatt) else {
            return;
        };
        // Punkte, die sich mitbewegen: Pins der Bauteile und Enden der Leitungen
        let mut fest = BTreeSet::new();
        let mut bewegt = BTreeSet::new();
        for t in &b.bauteile {
            let ziel = if ids.contains(&t.id) {
                &mut bewegt
            } else {
                &mut fest
            };
            ziel.extend(self.pin_punkte_am(t).into_iter().map(|p| (p.x, p.y)));
        }
        for l in b.leitungen.iter().filter(|l| ids.contains(&l.id)) {
            bewegt.extend(l.enden().map(|p| (p.x, p.y)));
        }
        // Leitungen, die auf einer mitbewegten Schiene enden, gehen auch mit
        let schienen: Vec<(Punkt, Punkt)> = b
            .schienen
            .iter()
            .filter(|s| ids.contains(&s.id))
            .map(Schiene::strecke)
            .collect();
        let auf_schiene = |p: Punkt| {
            let mut s = schienen.iter();
            s.any(|(a, z)| crate::geometrie::auf_strecke(p, *a, *z))
        };
        let geht_mit = |p: Punkt| {
            !fest.contains(&(p.x, p.y)) && (bewegt.contains(&(p.x, p.y)) || auf_schiene(p))
        };
        let Some(b) = self.blaetter.iter_mut().find(|b| b.id == blatt) else {
            return;
        };
        for t in b.bauteile.iter_mut().filter(|t| ids.contains(&t.id)) {
            t.lage.position = t.lage.position + d;
        }
        for t in b.texte.iter_mut().filter(|t| ids.contains(&t.id)) {
            t.position = t.position + d;
        }
        for s in b.schienen.iter_mut().filter(|s| ids.contains(&s.id)) {
            schiene_schieben(s, d);
        }
        for l in &mut b.leitungen {
            let [anfang, ende] = l.enden();
            let drin = ids.contains(&l.id);
            // Eigene Leitung an einem fremden Pin: das Ende bleibt dort
            let (mit_a, mit_e) = if drin {
                let frei = |p: Punkt| !fest.contains(&(p.x, p.y));
                (frei(anfang), frei(ende))
            } else {
                (geht_mit(anfang), geht_mit(ende))
            };
            if mit_a && mit_e {
                l.punkte.iter_mut().for_each(|p| *p = *p + d);
            } else if mit_e {
                l.punkte = crate::modell::leitung_ende_ziehen(&l.punkte, ende + d);
            } else if mit_a {
                l.punkte.reverse();
                l.punkte = crate::modell::leitung_ende_ziehen(&l.punkte, anfang + d);
                l.punkte.reverse();
            }
        }
        b.leitungen.retain(|l| l.punkte.len() >= 2);
    }

    /// Mehrere Teile löschen. Gibt die Anzahl zurück.
    pub fn gruppe_loeschen(&mut self, ids: &BTreeSet<Id>) -> usize {
        let mut n = 0;
        for b in &mut self.blaetter {
            let vorher = b.schienen.len();
            b.schienen.retain(|s| !ids.contains(&s.id));
            n += vorher - b.schienen.len();
        }
        for &id in ids {
            let weg = self.bauteil_loeschen(id).is_ok()
                || self.leitung_loeschen(id).is_ok()
                || self.text_loeschen(id).is_ok();
            n += usize::from(weg);
        }
        n
    }

    fn pin_punkte_am(&self, t: &Bauteil) -> Vec<Punkt> {
        let lage: Lage = t.lage;
        let pins = self.symbole.get(&t.symbol).map(|s| s.pins.as_slice());
        let pins = pins.unwrap_or_default().iter();
        pins.map(|p| lage.anwenden(p.position)).collect()
    }
}

/// Kennzeichen mit neuem Gerätenamen: "-X1:3" → "-X4:3".
pub(crate) fn neues_kennzeichen(alt: &str, namen: &BTreeMap<String, String>) -> String {
    let geraet = geraet_von(alt);
    match namen.get(geraet) {
        Some(neu) => format!("{neu}{}", &alt[geraet.len()..]),
        None => alt.to_string(),
    }
}

/// Kennzeichen in einem Text mit umbenennen: "-K1 schaltet" → "-K4 schaltet".
pub(crate) fn umbenennen(text: &str, namen: &BTreeMap<String, String>) -> String {
    let zum_wort = |c: char| c.is_alphanumeric() || matches!(c, '-' | '+' | '=' | '.');
    let mut neu = String::new();
    let mut rest = text;
    while !rest.is_empty() {
        let ende = rest.find(|c| !zum_wort(c)).unwrap_or(rest.len());
        let (wort, danach) = rest.split_at(ende);
        neu.push_str(namen.get(wort).map_or(wort, String::as_str));
        let ende = danach.find(zum_wort).unwrap_or(danach.len());
        let (luecke, weiter) = danach.split_at(ende);
        neu.push_str(luecke);
        rest = weiter;
    }
    neu
}

#[cfg(test)]
mod tests;
