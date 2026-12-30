//! Zwei Stände eines Projekts vergleichen: Was ist neu, weg oder anders?
//!
//! Verglichen wird über die Ids. Das passt für zwei Stände derselben Datei,
//! nicht für zwei unabhängig gezeichnete Pläne.

use std::collections::BTreeMap;

use crate::modell::{Bauteil, Blatt, Id, Leitung, Projekt, WERT};

/// Art einer Änderung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Art {
    Neu,
    Weg,
    Anders,
}

/// Eine Änderung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aenderung {
    pub art: Art,
    /// Blatt (Id), `None` = ganzes Projekt
    pub blatt: Option<Id>,
    /// Betroffenes Objekt auf dem Blatt
    pub objekt: Option<Id>,
    pub text: String,
}

struct Sammler {
    liste: Vec<Aenderung>,
}

impl Sammler {
    fn dazu(&mut self, art: Art, blatt: Option<Id>, objekt: Option<Id>, text: String) {
        self.liste.push(Aenderung {
            art,
            blatt,
            objekt,
            text,
        });
    }

    /// Zwei Listen über die Id vergleichen.
    fn liste<T: PartialEq>(
        &mut self,
        blatt: Id,
        (alt, neu): (&[T], &[T]),
        id: impl Fn(&T) -> Id,
        name: impl Fn(&T) -> String,
        anders: impl Fn(&T, &T) -> String,
    ) {
        if alt == neu {
            return;
        }
        let vorher: BTreeMap<Id, &T> = alt.iter().map(|x| (id(x), x)).collect();
        let nachher: BTreeMap<Id, &T> = neu.iter().map(|x| (id(x), x)).collect();
        for x in neu {
            match vorher.get(&id(x)) {
                None => self.dazu(
                    Art::Neu,
                    Some(blatt),
                    Some(id(x)),
                    format!("{} neu", name(x)),
                ),
                Some(a) if *a != x => {
                    self.dazu(Art::Anders, Some(blatt), Some(id(x)), anders(a, x))
                }
                _ => {}
            }
        }
        for x in alt.iter().filter(|x| !nachher.contains_key(&id(x))) {
            let text = format!("{} gelöscht", name(x));
            self.dazu(Art::Weg, Some(blatt), Some(id(x)), text);
        }
    }
}

fn bauteil_anders(a: &Bauteil, b: &Bauteil) -> String {
    let mut was = Vec::new();
    if a.kennzeichen != b.kennzeichen {
        return format!("{} heißt jetzt {}", a.kennzeichen, b.kennzeichen);
    }
    if a.lage.position != b.lage.position {
        was.push("verschoben");
    }
    if a.lage.gespiegelt != b.lage.gespiegelt {
        was.push("gespiegelt");
    } else if a.lage.drehung != b.lage.drehung {
        was.push("gedreht");
    }
    if a.symbol != b.symbol {
        was.push("anderes Symbol");
    }
    if a.artikel != b.artikel {
        was.push("anderer Artikel");
    }
    if a.stromkreis != b.stromkreis {
        was.push("anderer Stromkreis");
    }
    if a.anschluesse != b.anschluesse {
        was.push("andere Anschlussnummern");
    }
    if a.funktion != b.funktion {
        was.push("andere Funktion");
    }
    if a.wert() != b.wert() {
        was.push("anderer Wert");
    }
    let rest = |t: &Bauteil| {
        let mut d = t.daten.clone();
        d.remove(WERT);
        d
    };
    if rest(a) != rest(b) {
        was.push("andere Daten");
    }
    if a.anhaenge != b.anhaenge {
        was.push("andere Anhänge");
    }
    if was.is_empty() {
        was.push("geändert");
    }
    format!("{} {}", b.kennzeichen, was.join(", "))
}

fn leitung_name(l: &Leitung) -> String {
    if l.nummer.is_empty() {
        "Leitung".into()
    } else {
        format!("Leitung {}", l.nummer)
    }
}

fn leitung_anders(a: &Leitung, b: &Leitung) -> String {
    let was = if a.punkte != b.punkte {
        "anderer Weg"
    } else {
        "andere Beschriftung"
    };
    format!("{}: {was}", leitung_name(b))
}

fn blatt_vergleichen(s: &mut Sammler, a: &Blatt, b: &Blatt) {
    if a == b {
        return;
    }
    let vorher = s.liste.len();
    s.liste(
        b.id,
        (&a.bauteile, &b.bauteile),
        |t| t.id,
        |t| t.kennzeichen.clone(),
        bauteil_anders,
    );
    s.liste(
        b.id,
        (&a.leitungen, &b.leitungen),
        |l| l.id,
        leitung_name,
        leitung_anders,
    );
    s.liste(
        b.id,
        (&a.schienen, &b.schienen),
        |x| x.id,
        |x| format!("Schiene {}", x.potenzial),
        |_, x| format!("Schiene {} geändert", x.potenzial),
    );
    s.liste(
        b.id,
        (&a.texte, &b.texte),
        |t| t.id,
        |t| format!("Text „{}“", t.text.lines().next().unwrap_or("")),
        |_, t| format!("Text „{}“ geändert", t.text.lines().next().unwrap_or("")),
    );
    s.liste(
        b.id,
        (&a.raeume, &b.raeume),
        |r| r.id,
        |r| format!("Raum {}", r.name),
        |_, r| format!("Raum {} geändert", r.name),
    );
    if a.name != b.name {
        let text = format!("Blatt „{}“ heißt jetzt „{}“", a.name, b.name);
        s.dazu(Art::Anders, Some(b.id), None, text);
    }
    if s.liste.len() == vorher {
        s.dazu(
            Art::Anders,
            Some(b.id),
            None,
            format!("Blatt „{}“ eingestellt", b.name),
        );
    }
}

/// Stehen die Blätter, die es in beiden Ständen gibt, anders herum?
fn umsortiert(alt: &Projekt, neu: &Projekt) -> bool {
    let gemeinsame = |p: &Projekt, q: &Projekt| -> Vec<Id> {
        let ids = p.blaetter.iter().map(|b| b.id);
        ids.filter(|id| q.blatt(*id).is_some()).collect()
    };
    gemeinsame(alt, neu) != gemeinsame(neu, alt)
}

/// Alle Änderungen von `alt` nach `neu`, Blatt für Blatt.
pub fn vergleichen(alt: &Projekt, neu: &Projekt) -> Vec<Aenderung> {
    let mut s = Sammler { liste: Vec::new() };
    for b in &neu.blaetter {
        match alt.blatt(b.id) {
            Some(a) => blatt_vergleichen(&mut s, a, b),
            None => s.dazu(
                Art::Neu,
                Some(b.id),
                None,
                format!("Blatt „{}“ neu", b.name),
            ),
        }
    }
    for a in alt.blaetter.iter().filter(|a| neu.blatt(a.id).is_none()) {
        s.dazu(Art::Weg, None, None, format!("Blatt „{}“ gelöscht", a.name));
    }
    let teile = [
        (alt.name != neu.name, "Projektname"),
        (umsortiert(alt, neu), "Reihenfolge der Blätter"),
        (alt.schriftfeld != neu.schriftfeld, "Schriftfeld"),
        (
            alt.blattformat != neu.blattformat || alt.formblatt != neu.formblatt,
            "Blattvorlage",
        ),
        (alt.variablen != neu.variablen, "Variablen"),
        (alt.potenziale != neu.potenziale, "Potenziale"),
        (alt.symbole != neu.symbole, "Symbole"),
        (alt.stromkreise != neu.stromkreise, "Stromkreise"),
        (alt.kabel != neu.kabel, "Kabel"),
        (alt.platten != neu.platten, "Schrank-Aufbau"),
        (alt.platine != neu.platine, "Platine"),
        (alt.uebersetzungen != neu.uebersetzungen, "Übersetzungen"),
    ];
    for (_, name) in teile.into_iter().filter(|(anders, _)| *anders) {
        s.dazu(Art::Anders, None, None, format!("{name} geändert"));
    }
    s.liste
}

/// Kurztext für einen Schritt, z. B. "-K1 verschoben (+2)".
pub fn kurz(alt: &Projekt, neu: &Projekt) -> String {
    let liste = vergleichen(alt, neu);
    match liste.as_slice() {
        [] => "keine Änderung".into(),
        [eins] => eins.text.clone(),
        [eins, rest @ ..] => format!("{} (+{})", eins.text, rest.len()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometrie::Punkt;

    #[test]
    fn neu_weg_anders() {
        let mut a = Projekt::neu("P");
        let b1 = a.blatt_anlegen("Eins");
        let l1 = a
            .leitung_ziehen(b1, &[Punkt::mm(0, 0), Punkt::mm(9, 0)])
            .unwrap();
        let l2 = a
            .leitung_ziehen(b1, &[Punkt::mm(0, 5), Punkt::mm(9, 5)])
            .unwrap();
        let mut b = a.clone();
        assert!(vergleichen(&a, &b).is_empty());
        assert_eq!(kurz(&a, &b), "keine Änderung");
        b.leitung_loeschen(l1).unwrap();
        b.leitung_mut(l2).unwrap().nummer = "7".into();
        b.blatt_anlegen("Zwei");
        let v = vergleichen(&a, &b);
        let arten: Vec<Art> = v.iter().map(|x| x.art).collect();
        assert_eq!(arten, [Art::Anders, Art::Weg, Art::Neu]);
        assert_eq!(v[0].text, "Leitung 7: andere Beschriftung");
        assert_eq!(kurz(&a, &b), "Leitung 7: andere Beschriftung (+2)");
    }

    #[test]
    fn anderer_wert() {
        let mut a = Projekt::neu("P");
        let blatt = a.blatt_anlegen("Eins");
        a.symbol_hinzufuegen(crate::SymbolDef {
            name: "r".into(),
            kennbuchstabe: "R".into(),
            art: crate::SymbolArt::Allgemein,
            pins: Vec::new(),
            grafik: Vec::new(),
            quelle: None,
            verbunden: Vec::new(),
            einpolig: false,
        })
        .unwrap();
        let lage = crate::Lage::default();
        let id = a.bauteil_setzen(blatt, "r", "-R1", lage).unwrap();
        let mut b = a.clone();
        b.geraet_wert_setzen("-R1", "1k").unwrap();
        assert_eq!(kurz(&a, &b), "-R1 anderer Wert");
        b.daten_setzen(id, "strom", "2").unwrap();
        assert_eq!(kurz(&a, &b), "-R1 anderer Wert, andere Daten");
    }

    #[test]
    fn blaetter_sortiert() {
        let mut a = Projekt::neu("P");
        let ids = ["Eins", "Zwei", "Drei"].map(|n| a.blatt_anlegen(n));
        let mut b = a.clone();
        b.blatt_verschieben(ids[2], 1).unwrap();
        assert_eq!(kurz(&a, &b), "Reihenfolge der Blätter geändert");
        // Löschen und Anlegen ist kein Sortieren
        let mut c = a.clone();
        c.blatt_loeschen(ids[0]).unwrap();
        c.blatt_anlegen("Vier");
        assert_eq!(kurz(&a, &c), "Blatt „Vier“ neu (+1)");
    }
}
