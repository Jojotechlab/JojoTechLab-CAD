//! Klemmenplan: alle Klemmen einer Leiste mit Ziel innen/außen, Art und Brücken.
//!
//! Annahme (Ansicht von vorn auf die Leiste):
//! - Anschluss 1 (oben im Stromlaufplan) = **innen**, also zum Schrank hin.
//! - Anschluss 2 (unten) = **außen**, also zum Feld (Motor, Taster an der Maschine).
//!
//! ```text
//!   innen (Schrank)        -X1        außen (Feld)
//!   -Q2:2  ───────────── [ 1 ] ───────────── -M1:U1
//!   -Q2:4  ───────────── [ 2 ] ───────────── -M1:V1
//! ```

use ecad_core::geraete::{Geraete, klemmenleisten_mit};
use ecad_core::schnell::SchnellMap;
use ecad_core::{KlemmenEintrag, Netz, Netzliste, Projekt, alle_netzlisten};

/// Netze eines Blatts nach (Kennzeichen, Pin).
type NetzIndex<'a> = SchnellMap<(&'a str, &'a str), &'a Netz>;

/// Art einer Klemme, abgeleitet vom Potenzial (wichtig für Farbe und Bestellung).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Klemmenart {
    /// Normale Durchgangsklemme (grau)
    Durchgang,
    /// Neutralleiter-Klemme (blau)
    Neutral,
    /// Schutzleiter-Klemme (grün-gelb) – sicherheitsrelevant!
    Schutzleiter,
}

impl Klemmenart {
    pub fn name(self) -> &'static str {
        match self {
            Klemmenart::Durchgang => "Durchgang",
            Klemmenart::Neutral => "N",
            Klemmenart::Schutzleiter => "PE",
        }
    }
}

/// Eine Zeile im Klemmenplan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KlemmenZeile {
    /// Bauteil der Klemme (zum Bearbeiten der Funktion)
    pub bauteil: ecad_core::Id,
    /// Klemmennummer, z. B. "1" oder "PE"
    pub nummer: String,
    /// Wo die Klemme im Plan steht, z. B. "6.D3"
    pub verweis: String,
    /// Ziele innen (Anschluss 1), z. B. ["-Q2:2"] oder ["L1"] bei einer Schiene
    pub innen: Vec<String>,
    /// Ziele außen (Anschluss 2)
    pub aussen: Vec<String>,
    pub art: Klemmenart,
    /// Funktion, z. B. "Motor 3~ U1" (von Hand oder Vorschlag aus dem Plan)
    pub funktion: String,
    /// true = Funktion von Hand eingetragen
    pub funktion_hand: bool,
    /// Brücke zur nächsten Klemme (gleiches Potenzial bzw. gleiches Netz innen)
    pub bruecke: bool,
}

/// Eine Klemmenleiste mit Zeilen und Hinweisen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leiste {
    /// z. B. "-X1"
    pub name: String,
    pub klemmen: Vec<KlemmenZeile>,
    /// Hinweise, z. B. Lücken in der Nummerierung oder offene Klemmen
    pub hinweise: Vec<String>,
}

/// Was an einem Anschluss der Klemme hängt: andere Geräte-Anschlüsse und Potenziale.
/// Dazu ein Schlüssel für die Brücken-Erkennung (Blatt + Netz).
fn ziele(
    netze: Option<&NetzIndex>,
    blatt: usize,
    kennzeichen: &str,
    pin: Option<&str>,
) -> (Vec<String>, Option<String>, Vec<String>) {
    let Some(netz) = pin.and_then(|p| netze?.get(&(kennzeichen, p))) else {
        return (Vec::new(), None, Vec::new());
    };
    // Klemmen der gleichen Leiste zeigen wir nicht als Ziel (das ist die Brücke)
    let leiste = kennzeichen.split(':').next().unwrap_or(kennzeichen);
    let gleiche_leiste = |k: &str| k.split(':').next() == Some(leiste) && k.contains(':');
    let mut ziele: Vec<String> = netz.namen();
    ziele.extend(
        netz.anschluesse
            .iter()
            .filter(|a| a.kennzeichen != kennzeichen && !gleiche_leiste(&a.kennzeichen))
            .map(|a| a.to_string()),
    );
    (ziele, Some(format!("{blatt}/{}", netz.name)), netz.namen())
}

/// Klemmenplan des ganzen Projekts, Leisten sortiert nach Name.
pub fn klemmenplan(projekt: &Projekt) -> Vec<Leiste> {
    klemmenplan_mit(projekt, &alle_netzlisten(projekt))
}

/// Wie `klemmenplan`, mit schon berechneten Netzlisten aller Blätter.
pub fn klemmenplan_mit(projekt: &Projekt, netze: &[Netzliste]) -> Vec<Leiste> {
    let index: Vec<NetzIndex> = netze.iter().map(Netzliste::nach_anschluss).collect();
    let geraete = Geraete::neu(projekt);
    let mut leisten = Vec::new();
    for (name, eintraege) in klemmenleisten_mit(projekt, netze) {
        let mut klemmen = Vec::new();
        // Schlüssel für Brücken: (Potenziale innen, Netz innen)
        let mut schluessel: Vec<(Vec<String>, Option<String>)> = Vec::new();
        let mut hinweise = Vec::new();
        for e in &eintraege {
            let zeile = zeile_bauen(projekt, &index, &geraete, e, &mut schluessel);
            if zeile.innen.is_empty() && zeile.aussen.is_empty() {
                hinweise.push(format!(
                    "Klemme {name}:{} ist an keiner Seite angeschlossen",
                    e.nummer
                ));
            }
            klemmen.push(zeile);
        }
        // Brücken: Nachbarn mit gleichem Potenzial oder gleichem Netz (innen)
        for i in 0..klemmen.len().saturating_sub(1) {
            let (pot_a, netz_a) = &schluessel[i];
            let (pot_b, netz_b) = &schluessel[i + 1];
            let gleiches_potenzial = !pot_a.is_empty() && pot_a == pot_b;
            let gleiches_netz = netz_a.is_some() && netz_a == netz_b;
            klemmen[i].bruecke = gleiches_potenzial || gleiches_netz;
        }
        // Lücken in der Nummerierung (nur bei Zahlen)
        let zahlen: Vec<u32> = klemmen
            .iter()
            .filter_map(|k| k.nummer.parse().ok())
            .collect();
        for paar in zahlen.windows(2) {
            if paar[1] > paar[0] + 1 {
                let fehlt = if paar[1] == paar[0] + 2 {
                    format!("{}", paar[0] + 1)
                } else {
                    format!("{}–{}", paar[0] + 1, paar[1] - 1)
                };
                hinweise.push(format!("Leiste {name}: Klemme {fehlt} fehlt (Lücke)"));
            }
        }
        leisten.push(Leiste {
            name,
            klemmen,
            hinweise,
        });
    }
    leisten
}

fn zeile_bauen(
    projekt: &Projekt,
    netze: &[NetzIndex],
    geraete: &Geraete,
    e: &KlemmenEintrag,
    schluessel: &mut Vec<(Vec<String>, Option<String>)>,
) -> KlemmenZeile {
    let (blatt, teil) = geraete.teil(e.bauteil).unzip();
    let blatt = blatt.unwrap_or(0);
    let pins: Vec<&str> = teil.map(|t| projekt.pins_von(t)).unwrap_or_default();
    let kz = teil.map(|t| t.kennzeichen.as_str()).unwrap_or("");
    let liste = netze.get(blatt);
    let (innen, netz_innen, pot_innen) = ziele(liste, blatt, kz, pins.first().copied());
    let (aussen, _, pot_aussen) = ziele(liste, blatt, kz, pins.get(1).copied());
    let hat = |n: &str| pot_innen.iter().chain(&pot_aussen).any(|p| p == n);
    let art = if hat("PE") || e.nummer.eq_ignore_ascii_case("PE") {
        Klemmenart::Schutzleiter
    } else if hat("N") || e.nummer.eq_ignore_ascii_case("N") {
        Klemmenart::Neutral
    } else {
        Klemmenart::Durchgang
    };
    let hand = teil.and_then(|t| t.funktion.clone());
    let funktion = match &hand {
        Some(h) => h.clone(),
        None => funktion_vorschlag(geraete, &pot_innen, &pot_aussen, &aussen, &innen),
    };
    schluessel.push((pot_innen, netz_innen));
    KlemmenZeile {
        bauteil: e.bauteil,
        funktion,
        funktion_hand: hand.is_some(),
        nummer: e.nummer.clone(),
        verweis: e.verweis.clone(),
        innen,
        aussen,
        art,
        bruecke: false,
    }
}

/// Funktion vorschlagen: Potenzial (L1, N, PE, 24V+ …), sonst das Gerät
/// im Feld mit Anschluss (z. B. "Motor 3~ U1"), sonst das Gerät innen.
fn funktion_vorschlag(
    geraete: &Geraete,
    pot_innen: &[String],
    pot_aussen: &[String],
    aussen: &[String],
    innen: &[String],
) -> String {
    let mut pot: Vec<&String> = pot_aussen.iter().chain(pot_innen).collect();
    pot.dedup();
    if !pot.is_empty() {
        return pot
            .iter()
            .map(|p| p.as_str())
            .collect::<Vec<_>>()
            .join(", ");
    }
    let ziel = aussen
        .iter()
        .chain(innen)
        .find(|z| z.contains(':') && !z.split(':').next().unwrap_or("").contains("-X"));
    let Some((geraet, pin)) = ziel.and_then(|z| z.split_once(':')) else {
        return String::new();
    };
    let anzeige = geraete
        .teile(geraet)
        .first()
        .map(|(_, t, _)| symbol_anzeige(&t.symbol))
        .unwrap_or_default();
    format!("{anzeige} {pin}").trim().to_string()
}

/// Anzeigename eines Symbols aus den Leisten (z. B. "motor" → "Motor 3~").
fn symbol_anzeige(symbol: &str) -> String {
    crate::symbole::STEUERUNG
        .iter()
        .chain(&crate::symbole::HAUPTSTROM)
        .find(|(n, _)| *n == symbol)
        .map(|(_, a)| a.to_string())
        .unwrap_or_else(|| {
            let mut c = symbol.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
                .replace('_', " ")
        })
}

/// Brücken-Zeichen je Klemme wie im Klemmenplan: "●┐" Anfang, "●┤" Mitte,
/// "●┘" Ende einer Brücke, "" = keine Brücke.
pub fn bruecken_zeichen(klemmen: &[KlemmenZeile]) -> Vec<&'static str> {
    (0..klemmen.len())
        .map(|i| {
            let nach_unten = klemmen[i].bruecke;
            let von_oben = i > 0 && klemmen[i - 1].bruecke;
            match (von_oben, nach_unten) {
                (false, true) => "●┐",
                (true, true) => "●┤",
                (true, false) => "●┘",
                (false, false) => "",
            }
        })
        .collect()
}

/// Klemmenplan als CSV (Trennzeichen ";", wie die Stückliste).
pub fn als_csv(leisten: &[Leiste]) -> String {
    // Spalten wie im Klemmenplan: Ziel | Funktion | Klemme | Brücke | Ziel
    let zeilen: Vec<Vec<String>> = leisten
        .iter()
        .flat_map(|l| l.klemmen.iter().map(move |k| (l, k)))
        .map(|(l, k)| {
            vec![
                l.name.clone(),
                k.innen.join(", "),
                k.funktion.clone(),
                k.nummer.clone(),
                if k.bruecke { "ja" } else { "" }.to_string(),
                k.aussen.join(", "),
                k.art.name().to_string(),
                k.verweis.clone(),
            ]
        })
        .collect();
    ecad_core::stueckliste::csv(
        &[
            "Leiste",
            "Ziel innen",
            "Funktion",
            "Klemme",
            "Brücke",
            "Ziel außen",
            "Art",
            "Ort",
        ],
        &zeilen,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecad_core::{Lage, Punkt};

    #[test]
    fn beispiel_klemmen_haben_ziele() {
        let (p, _) = ecad_lib::beispiel::schalter_lampe();
        let plan = klemmenplan(&p);
        let x1 = plan.iter().find(|l| l.name == "-X1").unwrap();
        assert_eq!(x1.klemmen.len(), 3);
        let k1 = &x1.klemmen[0];
        assert_eq!(k1.nummer, "1");
        // Innen am Schütz, außen am Motor
        assert!(k1.innen.iter().any(|z| z.starts_with("-K1:")), "{k1:?}");
        assert!(k1.aussen.iter().any(|z| z.starts_with("-M1:")), "{k1:?}");
        assert_eq!(k1.art, Klemmenart::Durchgang);
        // Drei Phasen: keine Brücken
        assert!(x1.klemmen.iter().all(|k| !k.bruecke));
        assert!(x1.hinweise.is_empty(), "{:?}", x1.hinweise);
    }

    #[test]
    fn pe_klemme_bruecke_und_luecke() {
        let (mut p, _) = ecad_lib::beispiel::schalter_lampe();
        let b = p.blatt_anlegen("Klemmen");
        p.schiene_setzen(b, "PE", Punkt::mm(0, 50).y).unwrap();
        p.schiene_setzen(b, "24V+", Punkt::mm(0, 30).y).unwrap();
        // -X5:1 und -X5:2 beide an 24V+ (Brücke), -X5:5 an PE, Lücke 3–4
        for (nr, x, schiene_y) in [(1, 60, 30), (2, 70, 30), (5, 80, 50)] {
            p.bauteil_setzen(
                b,
                "klemme",
                format!("-X5:{nr}"),
                Lage::bei(Punkt::mm(x, 100)),
            )
            .unwrap();
            p.leitung_ziehen(b, &[Punkt::mm(x, schiene_y), Punkt::mm(x, 95)])
                .unwrap();
        }
        let plan = klemmenplan(&p);
        let x5 = plan.iter().find(|l| l.name == "-X5").unwrap();
        assert!(x5.klemmen[0].bruecke, "{x5:?}");
        assert!(!x5.klemmen[1].bruecke, "{x5:?}");
        assert_eq!(x5.klemmen[2].art, Klemmenart::Schutzleiter);
        assert_eq!(x5.klemmen[0].innen, ["24V+"]);
        assert!(x5.klemmen[0].aussen.is_empty());
        assert!(
            x5.hinweise.iter().any(|h| h.contains("3–4 fehlt")),
            "{:?}",
            x5.hinweise
        );
    }

    #[test]
    fn offene_klemme_gibt_hinweis() {
        let (mut p, b) = ecad_lib::beispiel::schalter_lampe();
        p.bauteil_setzen(b, "klemme", "-X7:1", Lage::bei(Punkt::mm(300, 150)))
            .unwrap();
        let plan = klemmenplan(&p);
        let x7 = plan.iter().find(|l| l.name == "-X7").unwrap();
        assert_eq!(x7.hinweise.len(), 1);
    }

    #[test]
    fn csv_hat_kopf_und_zeilen() {
        let (p, _) = ecad_lib::beispiel::schalter_lampe();
        let csv = als_csv(&klemmenplan(&p));
        let zeilen: Vec<&str> = csv.lines().collect();
        assert_eq!(
            zeilen[0],
            "\u{feff}Leiste;Ziel innen;Funktion;Klemme;Brücke;Ziel außen;Art;Ort"
        );
        // Klemme 1: innen Schütz, Funktion = Motor-Anschluss, außen Motor
        assert!(
            zeilen[1].starts_with("-X1;-K1:2;Motor 3~ U1;1;;-M1:U1;Durchgang;"),
            "{csv}"
        );
    }

    #[test]
    fn funktion_von_hand_und_bruecken_zeichen() {
        let (mut p, _) = ecad_lib::beispiel::schalter_lampe();
        let id = klemmenplan(&p)[0].klemmen[1].bauteil;
        p.funktion_setzen(id, "Lüfter V").unwrap();
        let k = &klemmenplan(&p)[0].klemmen[1];
        assert_eq!((k.funktion.as_str(), k.funktion_hand), ("Lüfter V", true));
        p.funktion_setzen(id, "  ").unwrap();
        assert!(!klemmenplan(&p)[0].klemmen[1].funktion_hand);
        // Brücken: 1-2-3 gebrückt, 4 allein
        let mut zeilen = klemmenplan(&p)[0].klemmen.clone();
        zeilen.push(zeilen[0].clone());
        for (i, b) in [true, true, false, false].into_iter().enumerate() {
            zeilen[i].bruecke = b;
        }
        assert_eq!(bruecken_zeichen(&zeilen), ["●┐", "●┤", "●┘", ""]);
    }
}
