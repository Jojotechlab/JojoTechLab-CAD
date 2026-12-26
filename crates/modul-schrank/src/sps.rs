//! SPS: Symbole für Ein- und Ausgabebaugruppen und die E/A-Liste.
//!
//! Adressen zählen automatisch: erste Eingangsbaugruppe = Byte 0, zweite = Byte 1 …
//! Mit der Angabe "byte" am Bauteil lässt sich das Byte von Hand festlegen.
//!
//! ```text
//!   %E0.0 ── -K5:.0 ── -S1  "Start"
//!   %A0.3 ── -K6:.3 ── -Q2  "Motor Pumpe"
//! ```

use std::collections::{BTreeMap, BTreeSet};

use ecad_core::schnell::SchnellMap;
use ecad_core::{
    Bauteil, Form, Id, Laenge, Netzliste, PinDef, Projekt, Punkt, SymbolArt, SymbolDef,
};

/// Angabe am Bauteil: Byte von Hand.
pub const BYTE: &str = "byte";

fn pin(nummer: &str, x: f64, y: f64) -> PinDef {
    PinDef {
        nummer: nummer.into(),
        position: Punkt::mm_f(x, y),
        ..Default::default()
    }
}

fn text(t: &str, x: f64, y: f64, hoehe: f64) -> Form {
    Form::Text {
        position: Punkt::mm_f(x, y),
        text: t.into(),
        hoehe: Laenge::mm_f(hoehe),
    }
}

/// Kasten mit Anschlüssen: `oben` und `unten` als (Nummer, x in mm).
fn baugruppe(
    name: &str,
    titel: &str,
    oben: &[(String, f64)],
    unten: &[(String, f64)],
) -> SymbolDef {
    let alle = oben.iter().chain(unten).map(|(_, x)| x.abs());
    let halb = alle.fold(0.0, f64::max) + 5.0;
    let mut grafik = vec![Form::rechteck_mm((-halb, -7.5), (halb, 7.5))];
    let mut pins = Vec::new();
    for (liste, seite) in [(oben, -1.0), (unten, 1.0)] {
        for (n, x) in liste {
            pins.push(pin(n, *x, 10.0 * seite));
            grafik.push(Form::linie_mm(&[(*x, 10.0 * seite), (*x, 7.5 * seite)]));
        }
    }
    grafik.push(text(titel, 0.0, 0.0, 3.5));
    SymbolDef {
        name: name.into(),
        kennbuchstabe: "K".into(),
        art: SymbolArt::Allgemein,
        pins,
        grafik,
        quelle: None,
        verbunden: Vec::new(),
        einpolig: false,
    }
}

fn reihe(vorsilbe: &str, von: usize, n: usize, x0: f64) -> Vec<(String, f64)> {
    let name = |i: usize| (format!("{vorsilbe}{}", i + von), x0 + 10.0 * i as f64);
    (0..n).map(name).collect()
}

/// Eigene Symbole: Baugruppen mit 8 Ein-/Ausgängen und eine Kleinsteuerung.
pub fn symbole() -> Vec<SymbolDef> {
    let speisung = |a: &str, b: &str| vec![(a.to_string(), -35.0), (b.to_string(), 35.0)];
    let mut ausgaenge = Vec::new();
    for i in 0..4 {
        let x = -35.0 + 20.0 * i as f64;
        ausgaenge.push((format!("Q{}.1", i + 1), x));
        ausgaenge.push((format!("Q{}.2", i + 1), x + 10.0));
    }
    let mut eingaenge = vec![("L+".to_string(), -45.0), ("M".to_string(), 45.0)];
    eingaenge.extend(reihe("I", 1, 8, -35.0));
    vec![
        baugruppe(
            "sps_ein8",
            "SPS  8 digitale Eingänge",
            &reihe(".", 0, 8, -35.0),
            &speisung("L+", "M"),
        ),
        baugruppe(
            "sps_aus8",
            "SPS  8 digitale Ausgänge",
            &speisung("L+", "M"),
            &reihe(".", 0, 8, -35.0),
        ),
        baugruppe(
            "kleinsteuerung",
            "Kleinsteuerung  8E / 4A",
            &eingaenge,
            &ausgaenge,
        ),
    ]
}

/// Eine Zeile der E/A-Liste.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EaZeile {
    /// Adresse, z. B. "%E0.3" oder bei der Kleinsteuerung "I4"
    pub adresse: String,
    pub eingang: bool,
    /// Anschluss, z. B. "-K5:.3"
    pub anschluss: String,
    /// Angeschlossene Geräte (durch Klemmen hindurch), z. B. "-S1"
    pub geraete: Vec<String>,
    /// Funktion aus dem Plan, z. B. "Taster Ein"
    pub funktion: String,
    pub bauteil: Id,
    pub blatt: usize,
}

impl EaZeile {
    pub fn belegt(&self) -> bool {
        !self.geraete.is_empty()
    }
}

/// Ist der Pin ein Ein- oder Ausgang? Gibt (Eingang?, Bitnummer, Anzeige) zurück.
fn kanal(symbol: &str, nummer: &str) -> Option<(bool, u32, Option<String>)> {
    match symbol {
        "sps_ein8" | "sps_aus8" => {
            let bit = nummer.strip_prefix('.')?.parse().ok()?;
            Some((symbol == "sps_ein8", bit, None))
        }
        "kleinsteuerung" => {
            if let Some(n) = nummer.strip_prefix('I') {
                return Some((true, n.parse().ok()?, Some(nummer.into())));
            }
            let (q, seite) = nummer.split_once('.')?;
            let n = q.strip_prefix('Q')?.parse().ok()?;
            // Relaisausgang: ".2" ist die Seite zum Gerät
            (seite == "2").then(|| (false, n, Some(q.into())))
        }
        _ => None,
    }
}

/// E/A-Liste des ganzen Projekts, sortiert wie im Plan.
/// Zweiter Wert: Hinweise, z. B. doppelte Adressen.
pub fn ea_liste(projekt: &Projekt, netze: &[Netzliste]) -> (Vec<EaZeile>, Vec<String>) {
    let mut zeilen = Vec::new();
    let mut hinweise = Vec::new();
    let bytes = bytes(projekt, &mut hinweise);
    let teile: SchnellMap<&str, &Bauteil> = projekt
        .blaetter
        .iter()
        .flat_map(|b| &b.bauteile)
        .map(|t| (t.kennzeichen.as_str(), t))
        .collect();
    // Funktion steht vielleicht an einem anderen Teil desselben Geräts
    let mut funktionen: BTreeMap<&str, &str> = BTreeMap::new();
    for t in projekt.blaetter.iter().flat_map(|b| &b.bauteile) {
        if let Some(f) = t.funktion.as_deref().filter(|f| !f.is_empty()) {
            funktionen.entry(&t.kennzeichen).or_insert(f);
        }
    }
    for (i, (blatt, liste)) in projekt.blaetter.iter().zip(netze).enumerate() {
        for t in &blatt.bauteile {
            for nummer in projekt.pins_von(t) {
                let Some((eingang, bit, anzeige)) = kanal(&t.symbol, nummer) else {
                    continue;
                };
                let adresse = anzeige.unwrap_or_else(|| {
                    let byte = bytes.get(&t.id).copied().unwrap_or(0);
                    format!("%{}{byte}.{bit}", if eingang { 'E' } else { 'A' })
                });
                let geraete = angeschlossen(projekt, liste, &teile, &t.kennzeichen, nummer);
                let mut namen = geraete.iter().filter_map(|g| funktionen.get(g.as_str()));
                zeilen.push(EaZeile {
                    adresse,
                    eingang,
                    anschluss: format!("{}:{nummer}", t.kennzeichen),
                    funktion: namen.next().map(|f| f.to_string()).unwrap_or_default(),
                    geraete,
                    bauteil: t.id,
                    blatt: i + 1,
                });
            }
        }
    }
    (zeilen, hinweise)
}

/// Byte je Baugruppe: von Hand oder das nächste freie.
fn bytes(projekt: &Projekt, hinweise: &mut Vec<String>) -> BTreeMap<Id, u32> {
    let mut ergebnis = BTreeMap::new();
    for symbol in ["sps_ein8", "sps_aus8"] {
        let teile: Vec<&Bauteil> = projekt
            .blaetter
            .iter()
            .flat_map(|b| &b.bauteile)
            .filter(|t| t.symbol == symbol)
            .collect();
        let mut belegt = BTreeSet::new();
        let hand = |t: &Bauteil| t.daten.get(BYTE).and_then(|b| b.trim().parse::<u32>().ok());
        for t in &teile {
            if let Some(b) = hand(t) {
                if !belegt.insert(b) {
                    hinweise.push(format!("{}: Byte {b} ist doppelt vergeben", t.kennzeichen));
                }
                ergebnis.insert(t.id, b);
            }
        }
        for t in teile.iter().filter(|t| hand(t).is_none()) {
            let frei = (0..).find(|b| !belegt.contains(b)).unwrap_or(0);
            belegt.insert(frei);
            ergebnis.insert(t.id, frei);
        }
    }
    ergebnis
}

/// Geräte an einem Anschluss. Klemmen werden durchquert.
fn angeschlossen(
    projekt: &Projekt,
    netze: &Netzliste,
    teile: &SchnellMap<&str, &Bauteil>,
    kennzeichen: &str,
    nummer: &str,
) -> Vec<String> {
    let klemme = |k: &str| {
        let s = teile.get(k).and_then(|t| projekt.symbole.get(&t.symbol));
        s.is_some_and(|s| s.art == SymbolArt::Klemme)
    };
    let mut offen = vec![(kennzeichen.to_string(), nummer.to_string())];
    let mut gesehen = BTreeSet::new();
    let mut geraete = Vec::new();
    while let Some((k, p)) = offen.pop() {
        let Some(n) = netze.netz_von(&k, &p) else {
            continue;
        };
        // Über eine Schiene (24V) wäre alles mit allem verbunden
        if !gesehen.insert(n.name.clone()) || !n.potenziale.is_empty() {
            continue;
        }
        for a in &n.anschluesse {
            if a.kennzeichen == kennzeichen {
                continue;
            }
            if klemme(&a.kennzeichen) {
                let andere = if a.pin == "1" { "2" } else { "1" };
                offen.push((a.kennzeichen.clone(), andere.into()));
            } else if !geraete.contains(&a.kennzeichen) {
                geraete.push(a.kennzeichen.clone());
            }
        }
    }
    geraete
}

/// Name für die Variablentabelle: Funktion, sonst Gerät. Doppelte bekommen eine Nummer.
fn namen(zeilen: &[&EaZeile]) -> Vec<String> {
    let mut benutzt: BTreeMap<String, usize> = BTreeMap::new();
    let mut aus = Vec::new();
    for z in zeilen {
        let roh = match z.funktion.trim() {
            "" => z.geraete.first().map_or("", |g| g.trim_start_matches('-')),
            f => f,
        };
        let name: String = roh
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '_' })
            .collect();
        let n = benutzt.entry(name.to_lowercase()).or_default();
        *n += 1;
        aus.push(if *n == 1 { name } else { format!("{name}_{n}") });
    }
    aus
}

/// Zuordnungsliste als CSV. Spalten wie in üblichen SPS-Variablentabellen,
/// nur belegte Ein- und Ausgänge.
pub fn als_csv(zeilen: &[EaZeile]) -> String {
    let belegt: Vec<&EaZeile> = zeilen.iter().filter(|z| z.belegt()).collect();
    let tabelle: Vec<Vec<String>> = belegt
        .iter()
        .zip(namen(&belegt))
        .map(|(z, name)| {
            let teile = [
                z.geraete.join(", "),
                z.anschluss.clone(),
                z.funktion.clone(),
            ];
            let kommentar: Vec<String> = teile.into_iter().filter(|t| !t.is_empty()).collect();
            vec![
                name,
                "Bool".into(),
                z.adresse.clone(),
                kommentar.join(" | "),
                format!("Blatt {}", z.blatt),
            ]
        })
        .collect();
    let kopf = ["Name", "Datentyp", "Adresse", "Kommentar", "Plan"];
    ecad_core::stueckliste::csv(&kopf, &tabelle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecad_core::{Lage, alle_netzlisten};

    #[test]
    fn liste_mit_klemme_und_byte() {
        let mut p = Projekt::neu("T");
        crate::symbole_hinzufuegen(&mut p);
        let b = p.blatt_anlegen("1");
        let mut setzen = |s: &str, k: &str, x, y| {
            p.bauteil_setzen(b, s, k, Lage::bei(Punkt::mm(x, y)))
                .unwrap()
        };
        setzen("sps_ein8", "-K1", 100, 100);
        let zwei = setzen("sps_ein8", "-K2", 100, 200);
        setzen("sps_aus8", "-K3", 200, 100);
        // Eingang .0 über Klemme zum Taster
        setzen("klemme", "-X1:1", 65, 70);
        let s1 = setzen("taster", "-S1", 65, 40);
        p.leitung_ziehen(b, &[Punkt::mm(65, 90), Punkt::mm(65, 75)])
            .unwrap();
        p.leitung_ziehen(b, &[Punkt::mm(65, 65), Punkt::mm(65, 45)])
            .unwrap();
        p.funktion_setzen(s1, "Taster Ein").unwrap();
        let (z, h) = ea_liste(&p, &alle_netzlisten(&p));
        assert_eq!(z.len(), 24);
        assert!(h.is_empty());
        assert_eq!(z[0].adresse, "%E0.0");
        assert_eq!(z[0].geraete, ["-S1"]);
        assert_eq!(z[0].funktion, "Taster Ein");
        assert_eq!(
            (z[8].adresse.as_str(), z[16].adresse.as_str()),
            ("%E1.0", "%A0.0")
        );
        let csv = als_csv(&z);
        assert_eq!(csv.lines().count(), 2);
        assert!(csv.contains("Taster_Ein;Bool;%E0.0"), "{csv}");
        // Byte von Hand
        p.daten_setzen(zwei, BYTE, "0").unwrap();
        let (z, _) = ea_liste(&p, &alle_netzlisten(&p));
        assert_eq!(z[8].adresse, "%E0.0");
        assert_eq!(z[0].adresse, "%E1.0", "weicht dem festen Byte aus");
    }
}
