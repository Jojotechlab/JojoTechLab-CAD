//! Prüfregeln für die Hausinstallation (Etappe H4).
//!
//! SICHERHEITSRELEVANT, aber nur eine grobe Hilfe:
//! - Werte sind vereinfacht (keine Verlegeart, Häufung, Leitungslänge, Spannungsfall).
//! - Ausstattung nach DIN 18015-2 nur als Orientierung (Mindestausstattung).
//! - Die Anlage muss immer eine Elektrofachkraft planen und prüfen.

use std::collections::BTreeSet;

use ecad_core::schnell::SchnellMap;
use ecad_core::{Netzliste, Projekt, Stromkreis, alle_netzlisten};

pub use crate::nennstrom::nennstrom;
use crate::raeume::raeume;
use crate::verteiler::{Teilart, teilart, verteilerplan};

/// Wie schlimm ein Befund ist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Schwere {
    Fehler,
    Warnung,
    Hinweis,
}

/// Ein Ergebnis der Haus-Prüfung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HausBefund {
    pub schwere: Schwere,
    /// Blattnummer ab 1, `None` = ganzes Projekt
    pub blatt: Option<usize>,
    pub text: String,
}

/// Annahme: mehr Steckdosen-Plätze in einem Kreis sind ungewöhnlich.
pub const MAX_STECKDOSEN: usize = 10;

/// Querschnitt in mm² aus der Leitung lesen, z. B. "NYM-J 3×1,5" → 1,5.
pub fn querschnitt(leitung: &str) -> Option<f64> {
    let (_, rest) = leitung.rsplit_once(['×', 'x', 'X', '*'])?;
    let zahl: String = rest
        .trim()
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == ',' || *c == '.')
        .collect();
    zahl.replace(',', ".").parse().ok()
}

/// Größter Nennstrom für einen Querschnitt (Kupfer, vereinfacht).
/// Erster Wert: vorsichtig (Verlegung in Wand/Rohr), zweiter: günstigster Fall.
fn grenzen(mm2: f64) -> Option<(u32, u32)> {
    const TABELLE: [(f64, u32, u32); 7] = [
        (1.5, 16, 16),
        (2.5, 20, 25),
        (4.0, 25, 32),
        (6.0, 32, 40),
        (10.0, 40, 63),
        (16.0, 63, 80),
        (25.0, 80, 100),
    ];
    TABELLE
        .iter()
        .find(|(q, _, _)| (q - mm2).abs() < 0.01)
        .map(|&(_, a, b)| (a, b))
}

/// Mindestausstattung (Steckdosen, Leuchten) für einen Raum nach Name und Fläche.
/// Orientierung an DIN 18015-2; `None` = Raumart unbekannt.
pub fn mindestausstattung(name: &str, flaeche: f64) -> Option<(usize, usize)> {
    let n = name.to_lowercase();
    let hat = |w: &[&str]| w.iter().any(|x| n.contains(x));
    if hat(&["küche", "kueche"]) {
        Some((5, 2))
    } else if hat(&["bad", "dusche"]) {
        Some((2, 2))
    } else if hat(&["flur", "diele"]) {
        Some((1, 1))
    } else if hat(&["wohn", "schlaf", "kind", "arbeit", "gäste", "zimmer"]) {
        Some(match flaeche {
            f if f <= 12.0 => (3, 1),
            f if f <= 20.0 => (4, 1),
            _ => (5, 2),
        })
    } else {
        None
    }
}

/// Alle Haus-Regeln ausführen.
pub fn pruefen(projekt: &Projekt) -> Vec<HausBefund> {
    pruefen_mit(projekt, &alle_netzlisten(projekt))
}

/// Wie `pruefen`, mit schon berechneten Netzlisten aller Blätter.
pub fn pruefen_mit(projekt: &Projekt, netze: &[Netzliste]) -> Vec<HausBefund> {
    let mut befunde = Vec::new();
    let mut neu = |schwere, blatt, text: String| {
        befunde.push(HausBefund {
            schwere,
            blatt,
            text,
        })
    };

    // 1. Stromkreise: RCD, Schutz/Querschnitt, Anzahl Steckdosen
    let (zeilen, ohne) = verteilerplan(projekt);
    for z in &zeilen {
        let k = &z.kreis;
        if k.rcd.trim().is_empty() {
            if z.steckdosen > 0 {
                neu(
                    Schwere::Fehler,
                    None,
                    format!("{}: Steckdosen ohne RCD (30 mA nötig)", k.name),
                );
            } else if z.leuchten > 0 {
                neu(
                    Schwere::Warnung,
                    None,
                    format!("{}: Licht in Wohnung ohne RCD (30 mA nötig)", k.name),
                );
            } else {
                neu(
                    Schwere::Hinweis,
                    None,
                    format!("{}: kein RCD eingetragen – bitte prüfen", k.name),
                );
            }
        }
        schutz_pruefen(k, &mut neu);
        wert_pruefen(projekt, k, &mut neu);
        if z.steckdosen > MAX_STECKDOSEN {
            neu(
                Schwere::Warnung,
                None,
                format!(
                    "{}: {} Steckdosen – mehr als {MAX_STECKDOSEN}, Kreis aufteilen?",
                    k.name, z.steckdosen
                ),
            );
        }
        if !z.geraete.is_empty() && z.steckdosen + z.leuchten > 0 {
            neu(
                Schwere::Warnung,
                None,
                format!(
                    "{}: Großgerät {} teilt sich den Kreis mit anderen Verbrauchern",
                    k.name,
                    z.geraete.join(", ")
                ),
            );
        }
    }
    if !ohne.is_empty() {
        neu(
            Schwere::Hinweis,
            None,
            format!("Ohne Stromkreis: {}", ohne.join(", ")),
        );
    }

    // 2. Ein Netz darf nur zu einem Stromkreis gehören
    for (i, (blatt, liste)) in projekt.blaetter.iter().zip(netze).enumerate() {
        // Ohne zugeordnete Teile kann es keinen Konflikt geben
        if blatt.bauteile.iter().all(|t| t.stromkreis.is_none()) {
            continue;
        }
        // Nur Verbraucher und Schalter im Grundriss. Verteiler und Abzweigdosen
        // sammeln mehrere Kreise, im Stromlaufplan gehen alle auf N und PE.
        let mut teile = SchnellMap::default();
        for t in &blatt.bauteile {
            if matches!(teilart(&t.symbol), Some(a) if a != Teilart::Verteilung) {
                teile.entry(t.kennzeichen.as_str()).or_insert(t);
            }
        }
        for netz in &liste.netze {
            let mut kreise = BTreeSet::new();
            for a in &netz.anschluesse {
                let Some(teil) = teile.get(a.kennzeichen.as_str()) else {
                    continue;
                };
                // Gleiches Gerät mehrpolig auf demselben Blatt, z. B. "-X3:PE"
                if !projekt.pins_von(teil).contains(&a.pin.as_str()) {
                    continue;
                }
                if let Some(k) = &teil.stromkreis {
                    kreise.insert(k.as_str());
                }
            }
            if kreise.len() > 1 {
                let namen: Vec<&str> = kreise.into_iter().collect();
                neu(
                    Schwere::Fehler,
                    Some(i + 1),
                    format!(
                        "Netz {} verbindet Stromkreise {}",
                        netz.name,
                        namen.join(" und ")
                    ),
                );
            }
        }
    }

    // 3. Grundriss und Stromlaufplan: Was passt nicht zusammen, was fehlt?
    for (blatt, warnung, text) in crate::verknuepfung::pruefen(projekt) {
        let schwere = if warnung {
            Schwere::Warnung
        } else {
            Schwere::Hinweis
        };
        neu(schwere, blatt, text);
    }

    // 4. Ausstattung der Räume (nur Hinweis)
    for r in raeume(projekt) {
        let Some((steck, licht)) = mindestausstattung(&r.raum.name, r.flaeche) else {
            continue;
        };
        if r.steckdosen < steck || r.leuchten < licht {
            neu(
                Schwere::Hinweis,
                Some(r.blatt),
                format!(
                    "{}: {} Steckdosen / {} Leuchten, DIN 18015-2 empfiehlt mind. {steck} / {licht}",
                    r.raum.name, r.steckdosen, r.leuchten
                ),
            );
        }
    }

    befunde.sort_by_key(|b| b.schwere);
    befunde
}

/// Steht am LS-Schalter im Plan der gleiche Wert wie im Verteilerplan?
fn wert_pruefen(
    projekt: &Projekt,
    k: &Stromkreis,
    neu: &mut impl FnMut(Schwere, Option<usize>, String),
) {
    let ohne_luecken = |t: &str| t.replace(' ', "").to_uppercase();
    for (i, blatt) in projekt.blaetter.iter().enumerate() {
        for t in &blatt.bauteile {
            let schutz = t.symbol.starts_with("ls_") || t.symbol == "sicherung";
            let Some(wert) = t.wert().filter(|_| schutz) else {
                continue;
            };
            let vom_kreis = t.stromkreis.as_deref() == Some(k.name.as_str());
            if vom_kreis
                && !k.schutz.trim().is_empty()
                && ohne_luecken(wert) != ohne_luecken(&k.schutz)
            {
                let text = format!(
                    "{}: Am Bauteil steht {wert}, im Stromkreis {} steht {}",
                    t.kennzeichen, k.name, k.schutz
                );
                neu(Schwere::Warnung, Some(i + 1), text);
            }
        }
    }
}

/// Passt das Schutzorgan zum Querschnitt? (Leitungsschutz, sicherheitsrelevant)
fn schutz_pruefen(k: &Stromkreis, neu: &mut impl FnMut(Schwere, Option<usize>, String)) {
    if k.schutz.trim().is_empty() || k.leitung.trim().is_empty() {
        neu(
            Schwere::Hinweis,
            None,
            format!("{}: Schutz oder Leitung fehlt", k.name),
        );
        return;
    }
    let (Some(strom), Some(q)) = (nennstrom(&k.schutz), querschnitt(&k.leitung)) else {
        neu(
            Schwere::Hinweis,
            None,
            format!(
                "{}: \"{}\" / \"{}\" nicht lesbar, bitte von Hand prüfen",
                k.name, k.schutz, k.leitung
            ),
        );
        return;
    };
    let qt = ecad_core::grundriss::zahl(q, 1);
    match grenzen(q) {
        None => neu(
            Schwere::Hinweis,
            None,
            format!("{}: Querschnitt {qt} mm² nicht in der Tabelle", k.name),
        ),
        Some((_, max)) if strom > max => neu(
            Schwere::Fehler,
            None,
            format!(
                "{}: {} ist zu groß für {qt} mm² (Leitung nicht geschützt)",
                k.name, k.schutz
            ),
        ),
        Some((vorsichtig, _)) if strom > vorsichtig => neu(
            Schwere::Warnung,
            None,
            format!(
                "{}: {} bei {qt} mm² nur bei günstiger Verlegeart zulässig",
                k.name, k.schutz
            ),
        ),
        _ => {}
    }
}

/// Befunde als Text, eine Zeile je Befund.
pub fn als_text(befunde: &[HausBefund]) -> String {
    let mut t = String::new();
    for b in befunde {
        let stufe = match b.schwere {
            Schwere::Fehler => "FEHLER ",
            Schwere::Warnung => "WARNUNG",
            Schwere::Hinweis => "HINWEIS",
        };
        let ort = b.blatt.map(|n| format!("Blatt {n}: ")).unwrap_or_default();
        t.push_str(&format!("{stufe} {ort}{}\n", b.text));
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    fn beispiel() -> Projekt {
        let (mut p, _) = ecad_lib::beispiel::schalter_lampe();
        crate::beispiel_blatt(&mut p).unwrap();
        p
    }

    fn texte(p: &Projekt) -> Vec<String> {
        pruefen(p).into_iter().map(|b| b.text).collect()
    }

    #[test]
    fn dreimal_b32_ist_zu_gross_fuer_1_5_mm2() {
        let mut k = Stromkreis::neu("F1", "Herd");
        k.schutz = "3xB32".into();
        k.leitung = "NYM-J 5x1,5".into();
        let mut schwere = Vec::new();
        schutz_pruefen(&k, &mut |s, _, _| schwere.push(s));
        assert_eq!(schwere, vec![Schwere::Fehler]);
    }

    #[test]
    fn werte_lesen() {
        assert_eq!(nennstrom("B16"), Some(16));
        assert_eq!(nennstrom("C 20 A"), Some(20));
        assert_eq!(querschnitt("NYM-J 3×1,5"), Some(1.5));
        assert_eq!(querschnitt("NYM-J 5x2,5 mm²"), Some(2.5));
        assert_eq!(querschnitt("Kabel"), None);
    }

    #[test]
    fn ausstattung_nach_flaeche() {
        assert_eq!(mindestausstattung("Wohnzimmer", 24.9), Some((5, 2)));
        assert_eq!(mindestausstattung("Kinderzimmer", 11.0), Some((3, 1)));
        assert_eq!(mindestausstattung("Küche", 8.0), Some((5, 2)));
        assert_eq!(mindestausstattung("Abstellraum", 3.0), None);
    }

    #[test]
    fn beispiel_hat_keine_fehler() {
        let p = beispiel();
        let b = pruefen(&p);
        assert!(b.iter().all(|x| x.schwere != Schwere::Fehler), "{b:?}");
        // Herd-Kreis F3 ohne RCD: nur Hinweis
        assert!(texte(&p).iter().any(|t| t.starts_with("F3: kein RCD")));
        // Wohnzimmer 24,9 m² mit 3 Steckdosen: zu wenig
        assert!(
            texte(&p)
                .iter()
                .any(|t| t.starts_with("Wohnzimmer: 3 Steckdosen"))
        );
    }

    #[test]
    fn steckdose_ohne_rcd_ist_fehler() {
        let mut p = beispiel();
        let mut k = p.stromkreis("F2").unwrap().clone();
        k.rcd.clear();
        p.stromkreis_aendern("F2", k).unwrap();
        let b = pruefen(&p);
        assert_eq!(b[0].schwere, Schwere::Fehler);
        assert_eq!(b[0].text, "F2: Steckdosen ohne RCD (30 mA nötig)");
    }

    #[test]
    fn schutz_zu_gross() {
        let mut p = beispiel();
        let mut k = p.stromkreis("F1").unwrap().clone();
        k.schutz = "B20".into();
        p.stromkreis_aendern("F1", k.clone()).unwrap();
        assert!(
            texte(&p).contains(&"F1: B20 ist zu groß für 1,5 mm² (Leitung nicht geschützt)".into())
        );
        k.schutz = "B25".into();
        k.leitung = "NYM-J 3×2,5".into();
        p.stromkreis_aendern("F1", k).unwrap();
        assert!(texte(&p).iter().any(|t| t.contains("günstiger Verlegeart")));
    }

    #[test]
    fn wert_am_ls_passt_zum_stromkreis() {
        let mut p = beispiel();
        crate::stromlaufplan::beispiel_blatt(&mut p).unwrap();
        assert_eq!(p.bauteil("-UV1-F1").unwrap().wert(), Some("B16"));
        let falsch = |p: &Projekt| texte(p).into_iter().find(|t| t.contains("Am Bauteil"));
        assert_eq!(falsch(&p), None);
        p.geraet_wert_setzen("-UV1-F1", "b 16").unwrap();
        assert_eq!(falsch(&p), None, "nur anders geschrieben");
        p.geraet_wert_setzen("-UV1-F1", "B10").unwrap();
        let text = "-UV1-F1: Am Bauteil steht B10, im Stromkreis F1 steht B16";
        assert_eq!(falsch(&p).as_deref(), Some(text));
    }

    #[test]
    fn netz_mit_zwei_kreisen() {
        let mut p = beispiel();
        // Leuchte hängt an der Abzweigdose von F1 – jetzt F2 zuordnen
        let leuchte = p
            .blaetter
            .iter()
            .flat_map(|b| &b.bauteile)
            .find(|t| t.symbol == "leuchte")
            .map(|t| t.id)
            .unwrap();
        p.stromkreis_zuordnen(leuchte, Some("F2")).unwrap();
        let t = texte(&p);
        assert!(
            t.iter()
                .any(|x| x.contains("verbindet Stromkreise F1 und F2")),
            "{t:?}"
        );
    }
}
