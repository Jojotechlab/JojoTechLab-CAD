//! Geräte mit mehreren Teilen: Kontaktspiegel, Querverweise, Klemmenleisten.
//!
//! - Ein Schütz "-K1" besteht aus Spule (A1/A2) und Kontakten (1/2, 13/14 …).
//!   Alle Teile haben das gleiche Kennzeichen, können aber auf verschiedenen
//!   Blättern stehen.
//! - Unter der Spule steht der **Kontaktspiegel**: welche Kontakte es gibt und wo.
//! - Am Kontakt steht der **Querverweis**: wo die Spule ist (z. B. "2.C3").
//! - Steht ein Gerät im Grundriss und im Stromlaufplan, zeigt jede Seite, wo die
//!   andere ist (siehe `modell::ansichten`).
//! - Klemmen heißen "Leiste:Nummer", z. B. "-X2:1". Der **Klemmenplan** sammelt
//!   alle Klemmen einer Leiste, sortiert nach Nummer.

use std::collections::BTreeMap;

use crate::geometrie::{Laenge, Punkt};
use crate::modell::{Bauteil, Blatt, Id, Projekt, SymbolArt, geraet_von};
use crate::netze::{Netzliste, alle_netzlisten, klemmen_netze};
use crate::rahmen::seitenverweis;
use crate::schnell::SchnellMap;
use crate::verweise::anzeigen;

/// Ein Eintrag im Kontaktspiegel, z. B. Schließer 13/14 auf "3.B4".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KontaktEintrag {
    pub bauteil: Id,
    pub art: SymbolArt,
    /// Anschlüsse des Kontakts, z. B. "13/14" oder beim Wechsler "11/12/14"
    pub pins: String,
    /// Wo der Kontakt steht, z. B. "3.B4"
    pub verweis: String,
}

/// Eine Klemme im Klemmenplan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KlemmenEintrag {
    pub bauteil: Id,
    /// Klemmennummer, z. B. "1" oder "PE"
    pub nummer: String,
    /// Wo die Klemme steht, z. B. "1.C2"
    pub verweis: String,
    /// Netz/Potenzial am ersten und zweiten Anschluss ("" = offen)
    pub ziel_1: String,
    pub ziel_2: String,
}

/// Alle Bauteile mit (Blattindex, Bauteil).
fn alle_teile(projekt: &Projekt) -> impl Iterator<Item = (usize, &Bauteil)> {
    projekt
        .blaetter
        .iter()
        .enumerate()
        .flat_map(|(i, b)| b.bauteile.iter().map(move |t| (i, t)))
}

/// Seitenverweis zur Position eines Bauteils, z. B. "2.C3".
fn adresse(projekt: &Projekt, blatt_index: usize, teil: &Bauteil) -> String {
    let blatt = &projekt.blaetter[blatt_index];
    blatt
        .vorlage
        .unwrap_or(projekt.blattformat)
        .feld_bei(teil.lage.position)
        .map(|f| seitenverweis(blatt_index + 1, f))
        .unwrap_or_else(|| format!("{}.?", blatt_index + 1))
}

/// Art eines Teils. Im Grundriss gibt es keine Spulen und Kontakte: Ein
/// einpoliges Symbol steht für das ganze Gerät.
fn art_von(projekt: &Projekt, teil: &Bauteil) -> SymbolArt {
    match projekt.symbole.get(&teil.symbol) {
        Some(s) if !s.einpolig || s.art == SymbolArt::Unterbrechung => s.art,
        _ => SymbolArt::default(),
    }
}

/// So viele Adressen passen unter ein Symbol, danach kommt "…".
const ADRESSEN_MAX: usize = 2;

/// Sortierschlüssel: Zahlen nach Wert, dann Text ("2" vor "10", "PE" am Ende).
fn natuerlich(text: &str) -> (bool, u64, &str) {
    let ende = text.find(|c: char| !c.is_ascii_digit());
    match text[..ende.unwrap_or(text.len())].parse::<u64>() {
        Ok(n) => (false, n, text),
        Err(_) => (true, 0, text),
    }
}

/// Verzeichnis aller Geräteteile im Projekt: Kennzeichen → Teile.
/// Einmal aufbauen und dann für viele Bauteile fragen. Für eine einzelne Frage
/// gibt es die Funktionen `kontaktspiegel`, `querverweis` und `querverweis_auto`.
pub struct Geraete<'a> {
    projekt: &'a Projekt,
    nach_id: SchnellMap<Id, (usize, &'a Bauteil)>,
    /// Teile in der Reihenfolge der Blätter
    nach_kennzeichen: SchnellMap<&'a str, Vec<Teil<'a>>>,
    /// Geräte, die einpolig in einem Grundriss stehen
    grundriss: SchnellMap<&'a str, Ansichten<'a>>,
}

/// Ein Gerät aus dem Grundriss mit allen Teilen, je Ansicht.
#[derive(Default)]
struct Ansichten<'a> {
    grundriss: Vec<(usize, &'a Bauteil)>,
    stromlaufplan: Vec<(usize, &'a Bauteil)>,
}

/// Ein Geräteteil: Blattindex, Bauteil und Art.
type Teil<'a> = (usize, &'a Bauteil, SymbolArt);

impl<'a> Geraete<'a> {
    pub fn neu(projekt: &'a Projekt) -> Geraete<'a> {
        Self::sammeln(projekt, alle_teile(projekt))
    }

    /// Nur das Gerät, zu dem dieses Teil gehört (für eine einzelne Frage).
    fn nur(projekt: &'a Projekt, teil: Id) -> Geraete<'a> {
        let geraet = alle_teile(projekt)
            .find(|(_, t)| t.id == teil)
            .map(|(_, t)| geraet_von(&t.kennzeichen));
        let teile = alle_teile(projekt).filter(|(_, t)| Some(geraet_von(&t.kennzeichen)) == geraet);
        Self::sammeln(projekt, teile)
    }

    fn sammeln(
        projekt: &'a Projekt,
        teile: impl Iterator<Item = (usize, &'a Bauteil)>,
    ) -> Geraete<'a> {
        let mut grundriss: SchnellMap<&str, Ansichten> = SchnellMap::default();
        let mut nach_id = SchnellMap::default();
        let mut nach_kennzeichen: SchnellMap<&str, Vec<Teil>> = SchnellMap::default();
        for (i, t) in teile {
            nach_id.entry(t.id).or_insert((i, t));
            let liste = nach_kennzeichen.entry(&t.kennzeichen).or_default();
            liste.push((i, t, art_von(projekt, t)));
            if projekt.ist_einpolig(t) {
                let g = grundriss.entry(geraet_von(&t.kennzeichen)).or_default();
                g.grundriss.push((i, t));
            }
        }
        // Zu Geräten im Grundriss die Teile aus dem Stromlaufplan suchen.
        // Die Klemme "-X2:1" gehört zur Abzweigdose "-X2".
        if !grundriss.is_empty() {
            for (i, t) in alle_teile(projekt) {
                if let Some(g) = grundriss.get_mut(geraet_von(&t.kennzeichen))
                    && !projekt.ist_einpolig(t)
                    && !projekt.ist_unterbrechung(t)
                {
                    g.stromlaufplan.push((i, t));
                }
            }
        }
        Geraete {
            projekt,
            nach_id,
            nach_kennzeichen,
            grundriss,
        }
    }

    /// Das gleiche Gerät in der anderen Ansicht: vom Grundriss zum
    /// Stromlaufplan und zurück, mit Blattindex. Leer = nicht verknüpft.
    pub fn gegenstuecke(&self, teil: Id) -> &[(usize, &'a Bauteil)] {
        let Some((_, t)) = self.teil(teil) else {
            return &[];
        };
        match self.grundriss.get(geraet_von(&t.kennzeichen)) {
            _ if self.projekt.ist_unterbrechung(t) => &[],
            Some(g) if self.projekt.ist_einpolig(t) => &g.stromlaufplan,
            Some(g) => &g.grundriss,
            None => &[],
        }
    }

    /// Wo das Gerät in der anderen Ansicht steht, z. B. "8.B2".
    fn andere_ansicht(&self, teil: Id) -> Option<String> {
        let mut orte: Vec<String> = Vec::new();
        for (i, t) in self.gegenstuecke(teil) {
            let ort = adresse(self.projekt, *i, t);
            if !orte.contains(&ort) {
                orte.push(ort);
            }
        }
        let mehr = orte.len() > ADRESSEN_MAX;
        orte.truncate(ADRESSEN_MAX);
        let text = orte.join(", ") + if mehr { " …" } else { "" };
        (!text.is_empty()).then_some(text)
    }

    /// Wo ein Teil steht, z. B. "2.C3".
    pub fn ort(&self, teil: Id) -> Option<String> {
        let (i, t) = self.teil(teil)?;
        Some(adresse(self.projekt, i, t))
    }

    /// Bauteil nach Id, mit Blattindex.
    pub fn teil(&self, id: Id) -> Option<(usize, &'a Bauteil)> {
        self.nach_id.get(&id).copied()
    }

    /// Alle Teile mit diesem Kennzeichen.
    pub fn teile(&self, kennzeichen: &str) -> &[Teil<'a>] {
        self.nach_kennzeichen
            .get(kennzeichen)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    /// Kontaktspiegel zu einer Spule: alle Kontakte mit gleichem Kennzeichen.
    /// Leer, wenn `spule` keine Spule ist.
    pub fn kontaktspiegel(&self, spule: Id) -> Vec<KontaktEintrag> {
        let Some((_, s)) = self.teil(spule) else {
            return Vec::new();
        };
        if art_von(self.projekt, s) != SymbolArt::Spule {
            return Vec::new();
        }
        let mut liste = Vec::new();
        for &(i, t, art) in self.teile(&s.kennzeichen) {
            if !art.ist_kontakt() {
                continue;
            }
            // Pins paarweise: 1/2, 3/4, 5/6 … (Wechsler zu dritt: 11/12/14)
            for kontakt in self.projekt.pins_von(t).chunks(art.pins_je_kontakt()) {
                liste.push(KontaktEintrag {
                    bauteil: t.id,
                    art,
                    pins: kontakt.join("/"),
                    verweis: adresse(self.projekt, i, t),
                });
            }
        }
        liste.sort_by(|a, b| natuerlich(&a.pins).cmp(&natuerlich(&b.pins)));
        liste
    }

    /// Automatischer Querverweis: beim Kontakt, wo die Spule ist. Bei einem
    /// Unterbrechungspunkt, wo es weitergeht (alle Partner mit gleichem Namen, z. B.
    /// "3.A1, 4.B2"). Sonst: wo das Gerät in der anderen Ansicht steht (Grundriss
    /// oder Stromlaufplan). `None` = nichts davon.
    pub fn querverweis_auto(&self, teil: Id) -> Option<String> {
        let (_, t) = self.teil(teil)?;
        let gleiche = self.teile(&t.kennzeichen);
        let art = art_von(self.projekt, t);
        if art == SymbolArt::Unterbrechung {
            let partner: Vec<String> = gleiche
                .iter()
                .filter(|(_, p, a)| p.id != t.id && *a == SymbolArt::Unterbrechung)
                .map(|(i, p, _)| adresse(self.projekt, *i, p))
                .collect();
            return (!partner.is_empty()).then(|| partner.join(", "));
        }
        let mut spulen = gleiche.iter().filter(|(_, _, a)| *a == SymbolArt::Spule);
        match spulen.next() {
            Some((i, s, _)) if art.ist_kontakt() => Some(adresse(self.projekt, *i, s)),
            // An Klemmen ist kein Platz: Der Verweis steht an der Dose im Grundriss
            _ if art == SymbolArt::Klemme => None,
            _ => self.andere_ansicht(teil),
        }
    }

    /// Angezeigter Querverweis: von Hand oder automatisch ("" = nichts).
    pub fn querverweis(&self, teil: Id) -> String {
        let hand = self.teil(teil).and_then(|(_, t)| t.verweis.clone());
        anzeigen(&hand, &self.querverweis_auto(teil))
    }
}

/// Siehe `Geraete::kontaktspiegel`.
pub fn kontaktspiegel(projekt: &Projekt, spule: Id) -> Vec<KontaktEintrag> {
    Geraete::nur(projekt, spule).kontaktspiegel(spule)
}

/// Siehe `Geraete::querverweis_auto`.
pub fn querverweis_auto(projekt: &Projekt, teil: Id) -> Option<String> {
    Geraete::nur(projekt, teil).querverweis_auto(teil)
}

/// Siehe `Geraete::querverweis`.
pub fn querverweis(projekt: &Projekt, teil: Id) -> String {
    Geraete::nur(projekt, teil).querverweis(teil)
}

/// Welche Klemmen auf einem Blatt am Anfang ihrer Leiste stehen. Nur links von
/// der ersten Klemme steht der Name der Leiste ("-X1  1 2 3").
pub struct Leistenanfang<'a>(SchnellMap<(&'a str, Laenge), Laenge>);

impl<'a> Leistenanfang<'a> {
    pub fn neu(blatt: &'a Blatt) -> Leistenanfang<'a> {
        // (Leiste, Y) → kleinstes X
        let mut links: SchnellMap<(&str, Laenge), Laenge> = SchnellMap::default();
        for t in &blatt.bauteile {
            if let Some((leiste, _)) = t.kennzeichen.rsplit_once(':') {
                let p = t.lage.position;
                let x = links.entry((leiste, p.y)).or_insert(p.x);
                *x = p.x.min(*x);
            }
        }
        Leistenanfang(links)
    }

    /// Steht links von `position` keine Klemme der gleichen Leiste?
    pub fn ist_anfang(&self, leiste: &str, position: Punkt) -> bool {
        self.0
            .get(&(leiste, position.y))
            .is_none_or(|x| *x >= position.x)
    }
}

/// Klemmenplan: Leiste (z. B. "-X2") → Klemmen, sortiert nach Nummer.
pub fn klemmenleisten(projekt: &Projekt) -> BTreeMap<String, Vec<KlemmenEintrag>> {
    klemmenleisten_mit(projekt, &alle_netzlisten(projekt))
}

/// Wie `klemmenleisten`, mit schon berechneten Netzlisten aller Blätter.
pub fn klemmenleisten_mit(
    projekt: &Projekt,
    netze: &[Netzliste],
) -> BTreeMap<String, Vec<KlemmenEintrag>> {
    let mut plan: BTreeMap<String, Vec<KlemmenEintrag>> = BTreeMap::new();
    for (i, blatt) in projekt.blaetter.iter().enumerate() {
        let liste = netze.get(i);
        for (t, _, pins) in klemmen_netze(projekt, blatt, liste) {
            let (leiste, nummer) = t
                .kennzeichen
                .rsplit_once(':')
                .unwrap_or((t.kennzeichen.as_str(), ""));
            let ziel = |n: usize| {
                let nr = pins.get(n).copied().flatten();
                nr.and_then(|nr| Some(liste?.netze.get(nr)?.name.clone()))
                    .unwrap_or_default()
            };
            let eintrag = KlemmenEintrag {
                bauteil: t.id,
                nummer: nummer.to_string(),
                verweis: adresse(projekt, i, t),
                ziel_1: ziel(0),
                ziel_2: ziel(1),
            };
            match plan.get_mut(leiste) {
                Some(klemmen) => klemmen.push(eintrag),
                None => {
                    plan.insert(leiste.to_string(), vec![eintrag]);
                }
            }
        }
    }
    for klemmen in plan.values_mut() {
        klemmen.sort_by(|a, b| natuerlich(&a.nummer).cmp(&natuerlich(&b.nummer)));
    }
    plan
}

#[cfg(test)]
mod tests;
