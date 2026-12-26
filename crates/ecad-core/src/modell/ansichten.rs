//! Zwei Ansichten, ein Gerät: Grundriss und Stromlaufplan.
//!
//! Im Grundriss steht ein Gerät einpolig: Ein Anschluss ist die ganze Leitung.
//! Im Stromlaufplan steht es mehrpolig, mit L, N und PE einzeln. Verknüpft sind
//! beide nur über das Kennzeichen:
//!
//! ```text
//!   Grundriss (Blatt 4)              Stromlaufplan (Blatt 8)
//!   Steckdose  -X3  ◀── gleich ──▶  Steckdose  -X3  (L, N, PE)
//!   Schalter   -S3  ◀── gleich ──▶  Kontakt    -S3  (L, 1)
//!   Dose       -X2  ◀── gleich ──▶  Klemmen    -X2:1, -X2:2 …
//! ```
//!
//! - Anschlüsse zählen je Ansicht: "1" im Grundriss und "1" im Stromlaufplan
//!   stoßen nicht zusammen.
//! - Elektrisch verbindet das gleiche Kennzeichen nichts. Netze entstehen weiter
//!   nur über Leitungen, Potenziale und Unterbrechungspunkte.
//! - Name und Stromkreis gelten für das ganze Gerät und gehen mit.

use super::*;

/// Haus-Symbole aus Plänen von vor den Ansichten: Name und Zahl der Anschlüsse
/// ("1", "2" …).
const HAUS_SYMBOLE: [(&str, usize); 12] = [
    ("steckdose", 1),
    ("steckdose_2fach", 1),
    ("ausschalter", 1),
    ("serienschalter", 1),
    ("wechselschalter", 1),
    ("kreuzschalter", 1),
    ("taster_haus", 1),
    ("leuchte", 1),
    ("abzweigdose", 4),
    ("verteiler", 3),
    ("herd", 1),
    ("durchlauferhitzer", 1),
];

/// Gerät zu einem Kennzeichen: Klemme "-X2:1" → "-X2", sonst unverändert.
pub fn geraet_von(kennzeichen: &str) -> &str {
    kennzeichen.split(':').next().unwrap_or(kennzeichen)
}

/// Ergebnis von `Projekt::kennzeichen_aendern_verknuepft`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Umbenannt {
    /// Neue Kontaktnummern, wenn die alten am Ziel belegt waren, z. B. "23/24"
    pub nummern: Option<String>,
    /// So viele Teile in der anderen Ansicht heißen jetzt auch so
    pub mitgegangen: usize,
}

impl SymbolDef {
    /// Alte Dateien kennen `einpolig` noch nicht: die eingebauten Haus-Symbole
    /// nachträglich markieren. Nur mit den Anschlüssen von früher: Wer seiner
    /// Steckdose selbst L, N und PE gegeben hat, meint den Stromlaufplan.
    pub fn einpolig_nachtragen(&mut self) {
        let wie_frueher = |(name, anzahl): &(&str, usize)| {
            *name == self.name
                && self.pins.len() == *anzahl
                && (1..)
                    .zip(&self.pins)
                    .all(|(n, p)| p.nummer == n.to_string())
        };
        if HAUS_SYMBOLE.iter().any(wie_frueher) {
            self.einpolig = true;
        }
    }
}

impl Projekt {
    /// Steht das Teil einpolig da, also im Grundriss?
    pub fn ist_einpolig(&self, teil: &Bauteil) -> bool {
        self.symbole.get(&teil.symbol).is_some_and(|s| s.einpolig)
    }

    /// Das gleiche Gerät in der anderen Ansicht (leer = nicht verknüpft).
    /// Für viele Fragen hintereinander: `Geraete::gegenstuecke`.
    pub fn gegenstuecke(&self, id: Id) -> Vec<&Bauteil> {
        self.andere_ansicht(id).0
    }

    /// Teile, die beim Umbenennen von `id` mitgehen: die andere Ansicht, wenn
    /// `id` in seiner Ansicht allein ist. Einer von mehreren Kontakten zieht
    /// nichts mit, er wechselt nur das Gerät.
    pub fn umbenennen_nimmt_mit(&self, id: Id) -> Vec<&Bauteil> {
        match self.andere_ansicht(id) {
            (andere, true) => andere,
            _ => Vec::new(),
        }
    }

    /// Teile des Geräts in der anderen Ansicht. Zweiter Wert: Ist `id` in seiner
    /// eigenen Ansicht das einzige Teil?
    fn andere_ansicht(&self, id: Id) -> (Vec<&Bauteil>, bool) {
        let mut andere = Vec::new();
        let mut allein = true;
        // Pläne ohne Grundriss-Symbole: nichts zu suchen
        let teil = self
            .symbole
            .values()
            .any(|s| s.einpolig)
            .then(|| self.bauteil_nach_id(id))
            .flatten()
            .filter(|t| !self.ist_unterbrechung(t));
        let Some(teil) = teil else {
            return (andere, allein);
        };
        let (name, einpolig) = (geraet_von(&teil.kennzeichen), self.ist_einpolig(teil));
        for t in self.blaetter.iter().flat_map(|b| &b.bauteile) {
            if t.id == id || geraet_von(&t.kennzeichen) != name || self.ist_unterbrechung(t) {
                continue;
            }
            if self.ist_einpolig(t) == einpolig {
                allein = false;
            } else {
                andere.push(t);
            }
        }
        (andere, allein)
    }

    /// Kennzeichen ändern (mit freien Kontaktnummern, siehe
    /// `kennzeichen_aendern_mit_nummern`). Das Gegenstück in der anderen Ansicht
    /// heißt danach auch so, die Klemmen einer Dose behalten ihre Nummer.
    /// Geht es an einer Stelle nicht, bleibt alles, wie es war.
    pub fn kennzeichen_aendern_verknuepft(
        &mut self,
        id: Id,
        neu: &str,
    ) -> Result<Umbenannt, Fehler> {
        let ziel = geraet_von(neu.trim());
        let mit: Vec<(Id, String)> = self
            .umbenennen_nimmt_mit(id)
            .into_iter()
            .map(|t| {
                let nummer = &t.kennzeichen[geraet_von(&t.kennzeichen).len()..];
                (t.id, format!("{ziel}{nummer}"))
            })
            .collect();
        let mut p = self.clone();
        let nummern = p.kennzeichen_aendern_mit_nummern(id, neu)?;
        for (teil, name) in &mit {
            p.kennzeichen_aendern(*teil, name)?;
        }
        *self = p;
        Ok(Umbenannt {
            nummern,
            mitgegangen: mit.len(),
        })
    }

    /// Ids der anderen Ansicht ohne Klemmen: Eine Klemme gehört zur Dose, nicht
    /// zu einem Stromkreis.
    pub(super) fn gleicher_stromkreis(&self, id: Id) -> Vec<Id> {
        let klemme = |t: &Bauteil| {
            let s = self.symbole.get(&t.symbol);
            s.is_some_and(|s| s.art == SymbolArt::Klemme)
        };
        if self.bauteil_nach_id(id).is_none_or(klemme) {
            return Vec::new();
        }
        let andere = self.gegenstuecke(id).into_iter();
        andere.filter(|t| !klemme(t)).map(|t| t.id).collect()
    }

    /// Nach dem Verknüpfen: Hat nur eine Ansicht einen Stromkreis, bekommt ihn
    /// die andere auch. Zwei verschiedene bleiben stehen (Hinweis in der Prüfung).
    pub(super) fn stromkreis_angleichen(&mut self, id: Id) {
        if self.stromkreise.is_empty() {
            return; // Plan ohne Haus: nichts zu suchen
        }
        let andere = self.gleicher_stromkreis(id);
        let kreis_von = |id: Id| self.bauteil_nach_id(id)?.stromkreis.clone();
        let alle = || std::iter::once(id).chain(andere.iter().copied());
        let Some(kreis) = alle().find_map(kreis_von) else {
            return;
        };
        for id in alle().collect::<Vec<_>>() {
            if let Ok(t) = self.bauteil_mut(id) {
                t.stromkreis.get_or_insert_with(|| kreis.clone());
            }
        }
    }

    /// Hat ein Gerät denselben Anschluss in beiden Ansichten, z. B. "-S3:1"?
    /// Programme von vor den Ansichten halten das für ein doppeltes Kennzeichen.
    pub fn anschluss_in_beiden_ansichten(&self) -> bool {
        let teile = |einpolig: bool| {
            let alle = self.blaetter.iter().flat_map(|b| &b.bauteile);
            alle.filter(move |t| self.ist_einpolig(t) == einpolig && !self.ist_unterbrechung(t))
        };
        let anschluesse = |t| {
            self.pins_von(t)
                .into_iter()
                .map(|p| (t.kennzeichen.as_str(), p))
        };
        let grundriss: crate::schnell::SchnellSet<(&str, &str)> =
            teile(true).flat_map(anschluesse).collect();
        !grundriss.is_empty()
            && teile(false)
                .flat_map(anschluesse)
                .any(|a| grundriss.contains(&a))
    }
}

#[cfg(test)]
#[path = "tests_ansichten.rs"]
mod tests;
