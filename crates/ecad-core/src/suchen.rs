//! Suchen und Ersetzen über alle Blätter.

use std::collections::{BTreeMap, BTreeSet};

use crate::modell::{Fehler, Id, Projekt, WERT};

/// Wo ein Text gefunden wurde.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ort {
    Kennzeichen,
    Wert,
    Funktion,
    Leitungsnummer,
    Text,
    Raum,
    Blattname,
}

impl Ort {
    pub fn name(self) -> &'static str {
        match self {
            Ort::Kennzeichen => "Kennzeichen",
            Ort::Wert => "Wert",
            Ort::Funktion => "Funktion",
            Ort::Leitungsnummer => "Leitungsnummer",
            Ort::Text => "Text",
            Ort::Raum => "Raum",
            Ort::Blattname => "Blattname",
        }
    }
}

/// Ein Fund.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fund {
    pub blatt: Id,
    /// Objekt auf dem Blatt (beim Blattnamen das Blatt selbst)
    pub objekt: Id,
    pub ort: Ort,
    pub text: String,
}

/// Was gesucht wird.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Suche {
    pub text: String,
    /// Groß- und Kleinschreibung beachten
    pub genau: bool,
    /// Nur ganze Texte ("-K1" findet nicht "-K10")
    pub ganz: bool,
}

impl Suche {
    fn passt(&self, t: &str) -> bool {
        if self.text.is_empty() {
            return false;
        }
        let (a, b) = if self.genau {
            (t.to_string(), self.text.clone())
        } else {
            (t.to_lowercase(), self.text.to_lowercase())
        };
        if self.ganz { a == b } else { a.contains(&b) }
    }

    /// Alle Stellen in `t` ersetzen.
    fn ersetzen(&self, t: &str, neu: &str) -> String {
        if self.ganz {
            return if self.passt(t) { neu.into() } else { t.into() };
        }
        if self.genau {
            return t.replace(&self.text, neu);
        }
        // Ohne Groß/klein: Zeichen für Zeichen vergleichen (Umlaute bleiben ganz)
        let gesucht: Vec<char> = self.text.chars().collect();
        let zeichen: Vec<char> = t.chars().collect();
        let gleich = |a: char, b: char| a.to_lowercase().eq(b.to_lowercase());
        let (mut aus, mut i) = (String::new(), 0);
        while i < zeichen.len() {
            let ende = i + gesucht.len();
            let treffer = !gesucht.is_empty()
                && ende <= zeichen.len()
                && zeichen[i..ende]
                    .iter()
                    .zip(&gesucht)
                    .all(|(a, b)| gleich(*a, *b));
            if treffer {
                aus.push_str(neu);
                i = ende;
            } else {
                aus.push(zeichen[i]);
                i += 1;
            }
        }
        aus
    }
}

/// Alle Fundstellen, Blatt für Blatt.
pub fn suchen(projekt: &Projekt, suche: &Suche) -> Vec<Fund> {
    let mut v = Vec::new();
    for b in &projekt.blaetter {
        let mut dazu = |objekt: Id, ort: Ort, text: &str| {
            if suche.passt(text) {
                v.push(Fund {
                    blatt: b.id,
                    objekt,
                    ort,
                    text: text.to_string(),
                });
            }
        };
        dazu(b.id, Ort::Blattname, &b.name);
        for t in &b.bauteile {
            dazu(t.id, Ort::Kennzeichen, &t.kennzeichen);
            if let Some(w) = t.wert() {
                dazu(t.id, Ort::Wert, w);
            }
            if let Some(f) = &t.funktion {
                dazu(t.id, Ort::Funktion, f);
            }
        }
        for l in &b.leitungen {
            dazu(l.id, Ort::Leitungsnummer, &l.nummer);
        }
        for t in &b.texte {
            dazu(t.id, Ort::Text, &t.text);
        }
        for r in &b.raeume {
            dazu(r.id, Ort::Raum, &r.name);
        }
    }
    v
}

/// An allen Fundstellen der gewählten Orte ersetzen. Gibt die Anzahl zurück.
/// Wäre der Plan danach widersprüchlich (z. B. Kennzeichen doppelt), ändert sich nichts.
pub fn ersetzen(
    projekt: &mut Projekt,
    suche: &Suche,
    neu: &str,
    orte: &BTreeSet<Ort>,
) -> Result<usize, Fehler> {
    let funde: Vec<Fund> = suchen(projekt, suche)
        .into_iter()
        .filter(|f| orte.contains(&f.ort))
        .collect();
    let mut p = projekt.clone();
    let vorher = p.pruefen().len();
    // Kennzeichen alle auf einmal, sonst stoßen -K1 und -K2 aneinander
    let mut umbenannt: BTreeMap<String, String> = BTreeMap::new();
    for f in &funde {
        let text = suche.ersetzen(&f.text, neu);
        match f.ort {
            Ort::Kennzeichen => {
                if text.trim().is_empty() {
                    return Err(Fehler::KennzeichenLeer);
                }
                let mut teile = p.blaetter.iter_mut().flat_map(|b| &mut b.bauteile);
                if let Some(t) = teile.find(|t| t.id == f.objekt) {
                    umbenannt.insert(f.text.clone(), text.clone());
                    t.kennzeichen = text;
                }
            }
            Ort::Wert => p.daten_setzen(f.objekt, WERT, &text)?,
            Ort::Funktion => p.funktion_setzen(f.objekt, &text)?,
            Ort::Leitungsnummer => p.leitung_mut(f.objekt)?.nummer = text,
            Ort::Text => {
                if text.trim().is_empty() {
                    return Err(Fehler::TextLeer);
                }
                p.text_mut(f.objekt)?.text = text;
            }
            Ort::Raum => p.raum_mut(f.objekt)?.name = text,
            Ort::Blattname => p.blatt_umbenennen(f.objekt, text)?,
        }
    }
    // Schrank, Platine und Kabel gehen mit
    p.einbau_umbenennen(&umbenannt);
    let geraet = |k: &str| k.split(':').next().unwrap_or(k).to_string();
    let geraete = umbenannt.iter().map(|(a, b)| (geraet(a), geraet(b)));
    p.kabel_umbenennen(&geraete.collect());
    let fehler = p.pruefen();
    if fehler.len() > vorher
        && let Some(f) = fehler.into_iter().next_back()
    {
        return Err(f);
    }
    *projekt = p;
    Ok(funde.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometrie::{Lage, Punkt};
    use crate::modell::{PinDef, SymbolArt, SymbolDef};

    fn plan() -> Projekt {
        let mut p = Projekt::neu("P");
        p.symbol_hinzufuegen(SymbolDef {
            name: "k".into(),
            kennbuchstabe: "K".into(),
            art: SymbolArt::Allgemein,
            pins: vec![PinDef {
                nummer: "1".into(),
                ..Default::default()
            }],
            grafik: Vec::new(),
            quelle: None,
            verbunden: Vec::new(),
            einpolig: false,
        })
        .unwrap();
        let b = p.blatt_anlegen("Motor Übersicht");
        for k in ["-K1", "-K10", "-K2"] {
            p.bauteil_setzen(b, "k", k, Lage::default()).unwrap();
        }
        p.text_setzen(b, Punkt::mm(1, 1), "Motor MOTOR", crate::texte::TEXT_HOEHE)
            .unwrap();
        p
    }

    fn suche(t: &str) -> Suche {
        Suche {
            text: t.into(),
            ..Suche::default()
        }
    }

    #[test]
    fn suchen_mit_und_ohne_ganz() {
        let p = plan();
        assert_eq!(suchen(&p, &suche("-k1")).len(), 2);
        let ganz = Suche {
            ganz: true,
            ..suche("-K1")
        };
        assert_eq!(suchen(&p, &ganz).len(), 1);
        assert_eq!(suchen(&p, &suche("")).len(), 0);
        assert_eq!(
            suche("ÜBER").ersetzen("Motor Übersicht", "x"),
            "Motor xsicht"
        );
    }

    #[test]
    fn ersetzen_alles_oder_nichts() {
        let mut p = plan();
        let alt = p.clone();
        let orte = BTreeSet::from([Ort::Kennzeichen]);
        // -K2 → -K1 gibt es schon
        assert!(ersetzen(&mut p, &suche("K2"), "K1", &orte).is_err());
        assert_eq!(p, alt);
        assert_eq!(ersetzen(&mut p, &suche("-K"), "-Q", &orte), Ok(3));
        assert!(p.bauteil("-Q10").is_some());
        let orte = BTreeSet::from([Ort::Text]);
        assert_eq!(ersetzen(&mut p, &suche("motor"), "Pumpe", &orte), Ok(1));
        assert_eq!(p.blaetter[0].texte[0].text, "Pumpe Pumpe");
        assert_eq!(p.blaetter[0].name, "Motor Übersicht");
    }

    #[test]
    fn wert_suchen_und_ersetzen() {
        let mut p = plan();
        for (k, w) in [("-K1", "10k"), ("-K2", "1k")] {
            p.geraet_wert_setzen(k, w).unwrap();
        }
        let ganz = Suche {
            ganz: true,
            ..suche("1K")
        };
        let funde = suchen(&p, &ganz);
        assert_eq!((funde.len(), funde[0].ort), (1, Ort::Wert));
        let orte = BTreeSet::from([Ort::Wert]);
        assert_eq!(ersetzen(&mut p, &ganz, "4k7", &orte), Ok(1));
        assert_eq!(p.bauteil("-K2").unwrap().wert(), Some("4k7"));
        assert_eq!(p.bauteil("-K1").unwrap().wert(), Some("10k"));
    }
}
