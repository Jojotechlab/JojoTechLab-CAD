//! Symbole im Plan erneuern.
//!
//! Jeder Plan speichert seine Symbole selbst. So sieht er überall gleich aus, neuere
//! Zeichnungen kommen aber nur auf Wunsch hinein. Jede Verbindung bleibt dabei, wie
//! sie war: Liegt ein Anschluss jetzt woanders, geht die Leitung mit. Geht das
//! nicht, bleibt das alte Symbol.

use super::drehen::{Zuordnung, allein, uebereinander, verbunden_wie};
use super::*;

/// Ein Symbol im Plan, das anders ist als das aktuelle mit dem gleichen Namen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SymbolUnterschied {
    pub symbol: String,
    /// So viele Bauteile im Plan benutzen es
    pub bauteile: usize,
    /// Die Zeichnung ist anders
    pub zeichnung: bool,
    /// Anschlüsse, die jetzt an einer anderen Stelle liegen
    pub verschoben: Vec<String>,
    /// Anschlüsse nur im aktuellen Symbol
    pub neu: Vec<String>,
    /// Anschlüsse nur im Plan
    pub weg: Vec<String>,
}

impl SymbolUnterschied {
    fn neu(plan: &SymbolDef, aktuell: &SymbolDef) -> SymbolUnterschied {
        let nur_in = |a: &SymbolDef, b: &SymbolDef| -> Vec<String> {
            let nummern = a.pins.iter().map(|p| &p.nummer);
            nummern
                .filter(|n| b.pin(n).is_none())
                .map(String::clone)
                .collect()
        };
        let woanders = |p: &&PinDef| {
            let jetzt = aktuell.pin(&p.nummer);
            jetzt.is_some_and(|j| j.position != p.position)
        };
        let verschoben = plan.pins.iter().filter(woanders);
        SymbolUnterschied {
            symbol: plan.name.clone(),
            bauteile: 0,
            zeichnung: plan.grafik != aktuell.grafik,
            verschoben: verschoben.map(|p| p.nummer.clone()).collect(),
            neu: nur_in(aktuell, plan),
            weg: nur_in(plan, aktuell),
        }
    }

    /// Hat das aktuelle Symbol die gleichen Anschlüsse? Sonst könnte es auch etwas
    /// ganz anderes sein, das nur zufällig so heißt.
    pub fn gleiche_anschluesse(&self) -> bool {
        self.neu.is_empty() && self.weg.is_empty()
    }

    /// Kurz für Liste und Meldung, z. B. "neue Zeichnung, Anschluss 2 fehlt".
    pub fn text(&self) -> String {
        let mut teile = Vec::new();
        if self.zeichnung {
            teile.push("neue Zeichnung".to_string());
        }
        for (liste, was) in [
            (&self.verschoben, "verschoben"),
            (&self.neu, "neu"),
            (&self.weg, "fehlt"),
        ] {
            if !liste.is_empty() {
                teile.push(format!("Anschluss {} {was}", liste.join(", ")));
            }
        }
        if teile.is_empty() {
            teile.push("andere Angaben".into());
        }
        teile.join(", ")
    }
}

impl Projekt {
    /// Welche Symbole im Plan sind anders als die aktuellen? `aktuell` = Symbol nach
    /// Name, `None` = kennt das Programm nicht (dann bleibt es, wie es ist).
    pub fn symbole_vergleichen<'a>(
        &self,
        aktuell: impl Fn(&str) -> Option<&'a SymbolDef>,
    ) -> Vec<SymbolUnterschied> {
        let anders = |s: &SymbolDef| {
            let neu = aktuell(&s.name).filter(|neu| *neu != s)?;
            Some(SymbolUnterschied {
                bauteile: self.teile_mit(&s.name).count(),
                ..SymbolUnterschied::neu(s, neu)
            })
        };
        self.symbole.values().filter_map(anders).collect()
    }

    /// Bauteile mit diesem Symbol, auf allen Blättern.
    fn teile_mit(&self, symbol: &str) -> impl Iterator<Item = &Bauteil> {
        let alle = self.blaetter.iter().flat_map(|b| &b.bauteile);
        alle.filter(move |t| t.symbol == symbol)
    }

    /// Symbol im Plan durch ein neues mit dem gleichen Namen ersetzen, Leitungen gehen
    /// mit. Gibt zurück, wie viele Bauteile es benutzen. Würde sich dabei eine
    /// Verbindung ändern, bleibt alles, wie es war ([`Fehler::SymbolPasstNicht`]).
    pub fn symbol_erneuern(&mut self, neu: SymbolDef) -> Result<usize, Fehler> {
        let name = neu.name.clone();
        let alt = self.symbole.get(&name).cloned();
        let alt = alt.ok_or_else(|| Fehler::SymbolUnbekannt(name.clone()))?;
        // Betroffene Blätter und ihre Verbindungen vorher
        let vorher: Vec<(usize, Blatt, Zuordnung)> = (0..self.blaetter.len())
            .filter(|&nr| self.blaetter[nr].bauteile.iter().any(|t| t.symbol == name))
            .map(|nr| (nr, self.blaetter[nr].clone(), self.zuordnung(nr)))
            .collect();
        let anzahl = self.symbol_ersetzen(neu)?;
        self.leitungen_zum_neuen(&alt);
        let grund = vorher.iter().find_map(|(nr, blatt, verbunden)| {
            let eigenes = |k: &str| self.teile_mit(&name).any(|t| t.kennzeichen == k);
            if let Some(wo) = verbindung_anders(verbunden, &self.zuordnung(*nr), eigenes) {
                return Some(format!("bei {wo} würde sich eine Verbindung ändern"));
            }
            let mehr = uebereinander(&self.blaetter[*nr]) > uebereinander(blatt);
            mehr.then(|| format!("auf Blatt {} lägen Leitungen übereinander", nr + 1))
        });
        let Some(grund) = grund else {
            return Ok(anzahl);
        };
        for (nr, blatt, _) in vorher {
            self.blaetter[nr] = blatt;
        }
        self.symbole.insert(name.clone(), alt);
        Err(Fehler::SymbolPasstNicht {
            symbol: name,
            grund,
        })
    }

    /// Das Symbol ist schon ersetzt: Leitungen von den alten Anschlüssen zu den neuen
    /// bringen, eigene Nummern von Anschlüssen vergessen, die es nicht mehr gibt.
    fn leitungen_zum_neuen(&mut self, alt: &SymbolDef) {
        let Some(neu) = self.symbole.get(&alt.name) else {
            return;
        };
        // (vorher, jetzt) für jeden Anschluss, den es noch gibt
        let paare: Vec<(Punkt, Punkt)> = alt
            .pins
            .iter()
            .filter_map(|p| Some((p.position, neu.pin(&p.nummer)?.position)))
            .collect();
        let weg: Vec<&PinDef> = alt
            .pins
            .iter()
            .filter(|p| neu.pin(&p.nummer).is_none())
            .collect();
        for t in self.blaetter.iter_mut().flat_map(|b| &mut b.bauteile) {
            if t.symbol == alt.name {
                weg.iter().for_each(|p| {
                    t.anschluesse.remove(&p.nummer);
                });
            }
        }
        if paare.iter().all(|(vorher, jetzt)| vorher == jetzt) {
            return;
        }
        let teile: Vec<(Id, Lage)> = self.teile_mit(&alt.name).map(|t| (t.id, t.lage)).collect();
        for (id, lage) in teile {
            let (von, nach): (Vec<Punkt>, Vec<Punkt>) = paare
                .iter()
                .map(|(a, b)| (lage.anwenden(*a), lage.anwenden(*b)))
                .unzip();
            // Kann nicht scheitern: Das Bauteil gibt es
            let _ = self.leitungen_umhaengen(id, &von, &nach);
        }
    }
}

/// Wo hat sich eine Verbindung geändert, z. B. "-K1:13"? Fallen Anschlüsse weg oder
/// kommen welche dazu, darf daran nichts hängen. Genannt wird möglichst ein Anschluss
/// der Bauteile, um die es geht (`eigenes`), nicht der am anderen Ende der Leitung.
fn verbindung_anders(
    vorher: &Zuordnung,
    nachher: &Zuordnung,
    eigenes: impl Fn(&str) -> bool,
) -> Option<String> {
    let anders = |a: &Zuordnung, b: &Zuordnung| {
        let nicht_frei = |k: &&(String, String)| !b.contains_key(*k) && !allein(a, k);
        let wo = verbunden_wie(a, b).or_else(|| a.keys().find(nicht_frei).cloned())?;
        let dabei = |(k, netz): &(&(String, String), &usize)| a[&wo] == **netz && eigenes(&k.0);
        let besser = a.iter().find(dabei).map(|(k, _)| k.clone());
        Some(besser.unwrap_or(wo))
    };
    let (kennzeichen, pin) = anders(vorher, nachher).or_else(|| anders(nachher, vorher))?;
    Some(match kennzeichen.is_empty() {
        true => pin,
        false => format!("{kennzeichen}:{pin}"),
    })
}

#[cfg(test)]
#[path = "tests_erneuern.rs"]
mod tests;
