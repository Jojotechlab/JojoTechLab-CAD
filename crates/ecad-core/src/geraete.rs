//! Geräte mit mehreren Teilen: Kontaktspiegel, Querverweise, Klemmenleisten.
//!
//! - Ein Schütz "-K1" besteht aus Spule (A1/A2) und Kontakten (1/2, 13/14 …).
//!   Alle Teile haben das gleiche Kennzeichen, können aber auf verschiedenen
//!   Blättern stehen.
//! - Unter der Spule steht der **Kontaktspiegel**: welche Kontakte es gibt und wo.
//! - Am Kontakt steht der **Querverweis**: wo die Spule ist (z. B. "2.C3").
//! - Klemmen heißen "Leiste:Nummer", z. B. "-X2:1". Der **Klemmenplan** sammelt
//!   alle Klemmen einer Leiste, sortiert nach Nummer.

use std::collections::BTreeMap;

use crate::geometrie::{Laenge, Punkt};
use crate::modell::{Bauteil, Blatt, Id, Projekt, SymbolArt};
use crate::netze::{Netzliste, alle_netzlisten, klemmen_netze};
use crate::rahmen::seitenverweis;
use crate::schnell::SchnellMap;
use crate::verweise::anzeigen;

/// Ein Eintrag im Kontaktspiegel, z. B. Schließer 13/14 auf "3.B4".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KontaktEintrag {
    pub bauteil: Id,
    pub art: SymbolArt,
    /// Anschlusspaar, z. B. "13/14"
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

fn art_von(projekt: &Projekt, teil: &Bauteil) -> SymbolArt {
    projekt
        .symbole
        .get(&teil.symbol)
        .map(|s| s.art)
        .unwrap_or_default()
}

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
}

/// Ein Geräteteil: Blattindex, Bauteil und Art.
type Teil<'a> = (usize, &'a Bauteil, SymbolArt);

impl<'a> Geraete<'a> {
    pub fn neu(projekt: &'a Projekt) -> Geraete<'a> {
        Self::sammeln(projekt, alle_teile(projekt))
    }

    /// Nur das Gerät, zu dem dieses Teil gehört (für eine einzelne Frage).
    fn nur(projekt: &'a Projekt, teil: Id) -> Geraete<'a> {
        let kennzeichen = alle_teile(projekt)
            .find(|(_, t)| t.id == teil)
            .map(|(_, t)| t.kennzeichen.as_str());
        let teile =
            alle_teile(projekt).filter(|(_, t)| Some(t.kennzeichen.as_str()) == kennzeichen);
        Self::sammeln(projekt, teile)
    }

    fn sammeln(
        projekt: &'a Projekt,
        teile: impl Iterator<Item = (usize, &'a Bauteil)>,
    ) -> Geraete<'a> {
        let mut nach_id = SchnellMap::default();
        let mut nach_kennzeichen: SchnellMap<&str, Vec<Teil>> = SchnellMap::default();
        for (i, t) in teile {
            nach_id.entry(t.id).or_insert((i, t));
            let liste = nach_kennzeichen.entry(&t.kennzeichen).or_default();
            liste.push((i, t, art_von(projekt, t)));
        }
        Geraete {
            projekt,
            nach_id,
            nach_kennzeichen,
        }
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
            // Pins paarweise: 1/2, 3/4, 5/6 …
            for paar in self.projekt.pins_von(t).chunks(2) {
                liste.push(KontaktEintrag {
                    bauteil: t.id,
                    art,
                    pins: paar.join("/"),
                    verweis: adresse(self.projekt, i, t),
                });
            }
        }
        liste.sort_by(|a, b| natuerlich(&a.pins).cmp(&natuerlich(&b.pins)));
        liste
    }

    /// Automatischer Querverweis eines Kontakts: wo ist die Spule? `None` ohne Spule.
    /// Bei einem Unterbrechungspunkt: wo geht es weiter (alle Partner mit gleichem
    /// Namen, z. B. "3.A1, 4.B2"). `None` ohne Partner.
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
        if !art.ist_kontakt() {
            return None;
        }
        gleiche
            .iter()
            .find(|(_, _, a)| *a == SymbolArt::Spule)
            .map(|(i, s, _)| adresse(self.projekt, *i, s))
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
mod tests {
    use super::*;
    use crate::geometrie::Lage;
    use crate::modell::{Fehler, PinDef, SymbolDef};

    fn symbol(name: &str, art: SymbolArt, pins: &[(&str, i64, i64)]) -> SymbolDef {
        SymbolDef {
            name: name.into(),
            kennbuchstabe: "K".into(),
            art,
            pins: pins
                .iter()
                .map(|(n, x, y)| PinDef {
                    nummer: (*n).into(),
                    name: String::new(),
                    position: Punkt::mm(*x, *y),
                    ..Default::default()
                })
                .collect(),
            grafik: Vec::new(),
            quelle: None,
            verbunden: Vec::new(),
        }
    }

    /// Blatt 1: Spule -K1 bei 2.C… ; Blatt 2: Hauptkontakte und Hilfskontakte.
    fn schuetz() -> (Projekt, Id, Id, Id) {
        let mut p = Projekt::neu("Test");
        // Test ist für A3 quer ausgelegt
        p.blattformat = crate::Blattformat::a3_quer();
        let s = [
            symbol("spule", SymbolArt::Spule, &[("A1", 0, -5), ("A2", 0, 5)]),
            symbol(
                "haupt",
                SymbolArt::Schliesser,
                &[
                    ("1", -10, -5),
                    ("2", -10, 5),
                    ("3", 0, -5),
                    ("4", 0, 5),
                    ("5", 10, -5),
                    ("6", 10, 5),
                ],
            ),
            symbol("no", SymbolArt::Schliesser, &[("13", 0, -5), ("14", 0, 5)]),
            symbol("nc", SymbolArt::Oeffner, &[("21", 0, -5), ("22", 0, 5)]),
            symbol("klemme", SymbolArt::Klemme, &[("1", 0, -5), ("2", 0, 5)]),
        ];
        for x in s {
            p.symbol_hinzufuegen(x).unwrap();
        }
        let b1 = p.blatt_anlegen("Steuerung");
        let b2 = p.blatt_anlegen("Haupt");
        let bei = |x, y| Lage::bei(Punkt::mm(x, y));
        // Spalte 2 (50..82,5 mm), Zeile C (67,5..95 mm)
        let spule = p.bauteil_setzen(b1, "spule", "-K1", bei(60, 80)).unwrap();
        p.bauteil_setzen(b1, "nc", "-K1", bei(150, 80)).unwrap();
        let haupt = p.bauteil_setzen(b2, "haupt", "-K1", bei(60, 50)).unwrap();
        let no = p.bauteil_setzen(b2, "no", "-K1", bei(200, 120)).unwrap();
        let _ = no;
        (p, spule, haupt, b2)
    }

    #[test]
    fn kontaktspiegel_zeigt_alle_kontakte() {
        let (p, spule, _, _) = schuetz();
        let k = kontaktspiegel(&p, spule);
        let text: Vec<String> = k
            .iter()
            .map(|e| format!("{} {}", e.pins, e.verweis))
            .collect();
        assert_eq!(
            text,
            [
                "1/2 2.B2",
                "3/4 2.B2",
                "5/6 2.B2",
                "13/14 2.D6",
                "21/22 1.C5"
            ]
        );
        assert_eq!(k[4].art, SymbolArt::Oeffner);
    }

    #[test]
    fn leistenname_nur_an_der_ersten_klemme() {
        let (mut p, _, _, b2) = schuetz();
        for (k, x, y) in [("-X1:1", 20, 9), ("-X1:2", 30, 9), ("-X1:3", 40, 8)] {
            p.bauteil_setzen(b2, "klemme", k, Lage::bei(Punkt::mm(x, y)))
                .unwrap();
        }
        let anfang = Leistenanfang::neu(p.blatt(b2).unwrap());
        assert!(anfang.ist_anfang("-X1", Punkt::mm(20, 9)));
        assert!(!anfang.ist_anfang("-X1", Punkt::mm(30, 9)));
        assert!(anfang.ist_anfang("-X1", Punkt::mm(40, 8)));
        assert!(anfang.ist_anfang("-X2", Punkt::mm(30, 9)));
    }

    #[test]
    fn verzeichnis_gleich_wie_einzelne_fragen() {
        let (p, _, _, _) = schuetz();
        let g = Geraete::neu(&p);
        for (_, t) in alle_teile(&p) {
            assert_eq!(g.querverweis(t.id), querverweis(&p, t.id));
            assert_eq!(g.kontaktspiegel(t.id), kontaktspiegel(&p, t.id));
        }
        assert_eq!(g.teile("-K1").len(), 4);
        assert!(g.teile("-K2").is_empty());
        assert!(g.querverweis_auto(Id(999)).is_none());
    }

    #[test]
    fn querverweis_am_kontakt() {
        let (mut p, spule, haupt, _) = schuetz();
        assert_eq!(querverweis(&p, haupt), "1.C2");
        // Spule selbst hat keinen Querverweis
        assert_eq!(querverweis(&p, spule), "");
        // Von Hand überschreiben und ausblenden
        p.blaetter[1].bauteile[0].verweis = Some("9.Z9".into());
        assert_eq!(querverweis(&p, haupt), "9.Z9");
        p.blaetter[1].bauteile[0].verweis = Some("-".into());
        assert_eq!(querverweis(&p, haupt), "");
        assert_eq!(querverweis_auto(&p, haupt).as_deref(), Some("1.C2"));
    }

    #[test]
    fn geraeteteile_duerfen_kennzeichen_teilen_aber_nicht_pins() {
        let (mut p, _, _, b2) = schuetz();
        // Zweiter 13/14-Kontakt am selben Schütz: Anschluss doppelt
        assert_eq!(
            p.bauteil_setzen(b2, "no", "-K1", Lage::bei(Punkt::mm(300, 50))),
            Err(Fehler::KennzeichenDoppelt("-K1".into()))
        );
        assert!(p.pruefen().is_empty());
    }

    #[test]
    fn klemmenplan_sortiert_und_mit_netz() {
        let (mut p, _, _, b2) = schuetz();
        for (nr, x) in [("10", 100), ("2", 120), ("PE", 140), ("1", 160)] {
            p.bauteil_setzen(
                b2,
                "klemme",
                format!("-X2:{nr}"),
                Lage::bei(Punkt::mm(x, 200)),
            )
            .unwrap();
        }
        // Klemme 1 oben an L1
        p.schiene_setzen(b2, "L1", Laenge::mm(180)).unwrap();
        p.leitung_ziehen(b2, &[Punkt::mm(160, 180), Punkt::mm(160, 195)])
            .unwrap();
        let plan = klemmenleisten(&p);
        let x2 = &plan["-X2"];
        let nummern: Vec<&str> = x2.iter().map(|k| k.nummer.as_str()).collect();
        assert_eq!(nummern, ["1", "2", "10", "PE"]);
        assert_eq!(x2[0].ziel_1, "L1");
        assert_eq!(x2[0].ziel_2, "");
        assert_eq!(x2[0].verweis, "2.G5");
    }
}
