//! Kabelplan: Kabel anlegen und Adern automatisch zuordnen.
//!
//! Ein Kabel "-W1" geht von einem Gerät (z. B. Klemmenleiste "-X5") zu einem
//! anderen (z. B. Motor "-M2"). Jede elektrische Verbindung zwischen den beiden
//! im Plan braucht eine Ader. Der Schutzleiter (PE) bekommt die grün-gelbe Ader.
//!
//! ```text
//!   -X5:1 ──── Ader 1 ────── -M2:U1
//!   -X5:2 ──── Ader 2 ────── -M2:V1
//!   -X5:3 ──── Ader 3 ────── -M2:W1
//!   PE    ──── GNYE  ────── -M2:PE
//! ```

use std::collections::BTreeSet;

use ecad_core::schnell::{SchnellMap, SchnellSet};
use ecad_core::verbund::schutzleiter_netze_mit;
use ecad_core::{Anschluss, Kabel, Netzliste, Projekt, alle_netzlisten};

use crate::bmk::Bmk;

/// Fehler beim Anlegen oder Ändern eines Kabels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KabelFehler {
    KennzeichenLeer,
    KennzeichenFalsch(String),
    Doppelt(String),
    Unbekannt(String),
}

impl std::fmt::Display for KabelFehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            KabelFehler::KennzeichenLeer => write!(f, "Kennzeichen des Kabels ist leer"),
            KabelFehler::KennzeichenFalsch(t) => write!(f, "Kennzeichen: {t}"),
            KabelFehler::Doppelt(k) => write!(f, "Kabel {k} gibt es schon"),
            KabelFehler::Unbekannt(k) => write!(f, "Kabel {k} gibt es nicht"),
        }
    }
}

impl std::error::Error for KabelFehler {}

fn kennzeichen_pruefen(k: &str) -> Result<(), KabelFehler> {
    if k.trim().is_empty() {
        return Err(KabelFehler::KennzeichenLeer);
    }
    Bmk::zerlegen(k)
        .map(|_| ())
        .map_err(|e| KabelFehler::KennzeichenFalsch(e.to_string()))
}

/// Kabel anlegen. Kennzeichen muss eindeutig und richtig geschrieben sein.
pub fn anlegen(projekt: &mut Projekt, kabel: Kabel) -> Result<(), KabelFehler> {
    kennzeichen_pruefen(&kabel.kennzeichen)?;
    if projekt
        .kabel
        .iter()
        .any(|k| k.kennzeichen == kabel.kennzeichen)
    {
        return Err(KabelFehler::Doppelt(kabel.kennzeichen));
    }
    projekt.kabel.push(kabel);
    projekt.kabel.sort_by_key(|k| sortier(&k.kennzeichen));
    Ok(())
}

/// Kabel ändern (auch das Kennzeichen).
pub fn aendern(projekt: &mut Projekt, alt: &str, neu: Kabel) -> Result<(), KabelFehler> {
    kennzeichen_pruefen(&neu.kennzeichen)?;
    let i = projekt
        .kabel
        .iter()
        .position(|k| k.kennzeichen == alt)
        .ok_or_else(|| KabelFehler::Unbekannt(alt.to_string()))?;
    if neu.kennzeichen != alt
        && projekt
            .kabel
            .iter()
            .any(|k| k.kennzeichen == neu.kennzeichen)
    {
        return Err(KabelFehler::Doppelt(neu.kennzeichen));
    }
    projekt.kabel[i] = neu;
    projekt.kabel.sort_by_key(|k| sortier(&k.kennzeichen));
    Ok(())
}

/// Kabel löschen.
pub fn loeschen(projekt: &mut Projekt, kennzeichen: &str) -> Result<(), KabelFehler> {
    let vorher = projekt.kabel.len();
    projekt.kabel.retain(|k| k.kennzeichen != kennzeichen);
    if projekt.kabel.len() == vorher {
        return Err(KabelFehler::Unbekannt(kennzeichen.to_string()));
    }
    Ok(())
}

/// Nächstes freies Kabel-Kennzeichen: -W1, -W2, …
pub fn naechstes(projekt: &Projekt) -> String {
    (1..)
        .map(|n| format!("-W{n}"))
        .find(|k| projekt.kabel.iter().all(|x| &x.kennzeichen != k))
        .expect("es gibt immer eine freie Nummer")
}

/// "-W2" vor "-W10".
fn sortier(k: &str) -> (String, u64, String) {
    let vorne: String = k.chars().take_while(|c| !c.is_ascii_digit()).collect();
    let zahl: String = k[vorne.len()..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    (vorne, zahl.parse().unwrap_or(0), k.to_string())
}

/// Eine Ader mit Ziel an beiden Enden.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ader {
    /// Aderkennung: "1", "2" … oder "GNYE" (grün-gelb)
    pub kennung: String,
    /// Anschluss am Anfang, z. B. "-X5:1" ("" = Reserve)
    pub von: String,
    /// Anschluss am Ende, z. B. "-M2:U1"
    pub nach: String,
}

/// Ergebnis für ein Kabel: Adern und Hinweise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aderliste {
    pub adern: Vec<Ader>,
    /// (Warnung?, Text). Warnung = wahrscheinlich falsch, sonst Hinweis.
    pub befunde: Vec<(bool, String)>,
    /// Wie viele Adern belegt sind
    pub belegt: usize,
}

/// Gerät eines Anschlusses: "-X5:1" → "-X5", "-M2" → "-M2".
fn geraet(kennzeichen: &str) -> &str {
    kennzeichen.split(':').next().unwrap_or(kennzeichen)
}

/// Anschluss als Text. Bei Klemmen nur "Leiste:Nummer" (die Seite ist klar).
fn anschluss_text(a: &Anschluss) -> String {
    if a.kennzeichen.contains(':') {
        a.kennzeichen.clone()
    } else {
        a.to_string()
    }
}

/// Adern eines Kabels aus dem Plan ermitteln.
/// Für mehrere Kabel: einmal `Aderplan` anlegen und dort fragen.
pub fn adern(projekt: &Projekt, kabel: &Kabel) -> Aderliste {
    let netze = alle_netzlisten(projekt);
    Aderplan::neu(projekt, &netze).adern(kabel)
}

/// Netze und Schutzleiter des Projekts, einmal berechnet für alle Kabel.
pub struct Aderplan<'a> {
    netze: &'a [Netzliste],
    /// (Blattnummer ab 1, Netzname), auch hinter Klemmen
    schutzleiter: SchnellSet<(usize, &'a str)>,
    /// Gerät → Netze, an denen es hängt: (Blattindex, Netzindex), sortiert
    nach_geraet: SchnellMap<&'a str, Vec<(usize, usize)>>,
}

impl<'a> Aderplan<'a> {
    /// `netze` = Netzlisten aller Blätter.
    pub fn neu(projekt: &'a Projekt, netze: &'a [Netzliste]) -> Aderplan<'a> {
        let mut nach_geraet: SchnellMap<&str, Vec<(usize, usize)>> = SchnellMap::default();
        for (i, liste) in netze.iter().enumerate() {
            for (n, netz) in liste.netze.iter().enumerate() {
                for a in &netz.anschluesse {
                    let orte = nach_geraet.entry(geraet(&a.kennzeichen)).or_default();
                    if orte.last() != Some(&(i, n)) {
                        orte.push((i, n));
                    }
                }
            }
        }
        Aderplan {
            netze,
            nach_geraet,
            schutzleiter: schutzleiter_netze_mit(projekt, netze),
        }
    }

    /// Adern eines Kabels aus dem Plan ermitteln.
    pub fn adern(&self, kabel: &Kabel) -> Aderliste {
        adern_mit(self, kabel)
    }
}

fn adern_mit(plan: &Aderplan, kabel: &Kabel) -> Aderliste {
    let mut befunde = Vec::new();
    // 1. Verbindungen von → nach suchen (je Netz eine), PE extra
    let mut verbindungen: BTreeSet<(String, String)> = BTreeSet::new();
    let mut pe: BTreeSet<(String, String)> = BTreeSet::new();
    // Nur Netze, an denen eines der beiden Geräte hängt
    let orte = [&kabel.von, &kabel.nach].map(|g| plan.nach_geraet.get(g.as_str()));
    let orte: BTreeSet<(usize, usize)> = orte.into_iter().flatten().flatten().copied().collect();
    for (i, n) in orte {
        let netz = &plan.netze[i].netze[n];
        let a = netz
            .anschluesse
            .iter()
            .find(|a| geraet(&a.kennzeichen) == kabel.von);
        let b = netz
            .anschluesse
            .iter()
            .find(|a| geraet(&a.kennzeichen) == kabel.nach);
        if a.is_none() && b.is_none() {
            continue;
        }
        let ist_pe = plan.schutzleiter.contains(&(i + 1, netz.name.as_str()));
        match (a, b) {
            (Some(a), Some(b)) if ist_pe => {
                pe.insert((anschluss_text(a), anschluss_text(b)));
            }
            (Some(a), Some(b)) => {
                verbindungen.insert((anschluss_text(a), anschluss_text(b)));
            }
            // Schutzleiter: eine Seite liegt auf PE, die andere ist im Schrank
            // geerdet (PE-Schiene). Ader trotzdem nötig.
            (Some(a), None) if ist_pe => {
                pe.insert((anschluss_text(a), "PE".into()));
            }
            (None, Some(b)) if ist_pe => {
                pe.insert(("PE".into(), anschluss_text(b)));
            }
            _ => {}
        }
    }
    let aufbau = kabel.aufbau();
    let mut adern = Vec::new();
    for (i, (von, nach)) in verbindungen.iter().enumerate() {
        adern.push(Ader {
            kennung: (i + 1).to_string(),
            von: von.clone(),
            nach: nach.clone(),
        });
    }
    let belegt_ohne_pe = adern.len();
    // Schutzleiter (nur eine Ader, auch wenn PE an mehreren Stellen liegt)
    // Bevorzugt eine Verbindung, bei der beide Enden im Plan stehen
    let ganz = pe.iter().find(|(v, n)| v != "PE" && n != "PE");
    if let Some((von, nach)) = ganz.or(pe.iter().next()) {
        let gnye = aufbau.as_ref().is_some_and(|a| a.mit_schutzleiter);
        if !gnye {
            befunde.push((
                true,
                format!(
                    "Kabel {}: Schutzleiter nötig, aber der Typ hat keine grün-gelbe Ader (z. B. 4G statt 4x) – sicherheitsrelevant",
                    kabel.kennzeichen
                ),
            ));
        }
        adern.push(Ader {
            kennung: if gnye { "GNYE".into() } else { "PE?".into() },
            von: von.clone(),
            nach: nach.clone(),
        });
    }
    let belegt = adern.len();
    match &aufbau {
        None => befunde.push((
            false,
            format!(
                "Kabel {}: Aderzahl unbekannt, im Typ fehlt z. B. \"4G1,5\"",
                kabel.kennzeichen
            ),
        )),
        Some(a) => {
            let frei_fuer_leiter = a.adern as usize - usize::from(a.mit_schutzleiter);
            if belegt_ohne_pe > frei_fuer_leiter {
                befunde.push((
                    true,
                    format!(
                        "Kabel {}: {} Adern nötig, Typ hat nur {}",
                        kabel.kennzeichen, belegt, a.adern
                    ),
                ));
            } else {
                // Reserve-Adern auflisten
                let reserve = frei_fuer_leiter - belegt_ohne_pe;
                for r in 0..reserve {
                    adern.insert(
                        belegt_ohne_pe + r,
                        Ader {
                            kennung: (belegt_ohne_pe + r + 1).to_string(),
                            von: String::new(),
                            nach: String::new(),
                        },
                    );
                }
                if a.mit_schutzleiter && pe.is_empty() {
                    adern.push(Ader {
                        kennung: "GNYE".into(),
                        von: String::new(),
                        nach: String::new(),
                    });
                }
            }
        }
    }
    if belegt == 0 {
        befunde.push((
            true,
            format!(
                "Kabel {}: keine Verbindung zwischen {} und {} im Plan gefunden",
                kabel.kennzeichen,
                if kabel.von.is_empty() {
                    "?"
                } else {
                    &kabel.von
                },
                if kabel.nach.is_empty() {
                    "?"
                } else {
                    &kabel.nach
                }
            ),
        ));
    }
    Aderliste {
        adern,
        befunde,
        belegt,
    }
}

/// Alle Befunde aller Kabel (für "Prüfen").
pub fn pruefen(projekt: &Projekt) -> Vec<(bool, String)> {
    pruefen_mit(projekt, &alle_netzlisten(projekt))
}

/// Wie `pruefen`, mit schon berechneten Netzlisten aller Blätter.
pub fn pruefen_mit(projekt: &Projekt, netze: &[Netzliste]) -> Vec<(bool, String)> {
    let plan = Aderplan::neu(projekt, netze);
    projekt
        .kabel
        .iter()
        .flat_map(|k| plan.adern(k).befunde)
        .collect()
}

/// Kabelplan als CSV: eine Zeile je Ader.
pub fn als_csv(projekt: &Projekt) -> String {
    let mut zeilen = Vec::new();
    let netze = alle_netzlisten(projekt);
    let plan = Aderplan::neu(projekt, &netze);
    for k in &projekt.kabel {
        for a in plan.adern(k).adern {
            zeilen.push(vec![
                k.kennzeichen.clone(),
                k.typ.clone(),
                k.laenge.clone(),
                a.kennung.to_string(),
                if a.von.is_empty() {
                    "Reserve".into()
                } else {
                    a.von.to_string()
                },
                a.nach.to_string(),
            ]);
        }
    }
    ecad_core::stueckliste::csv(&["Kabel", "Typ", "Länge", "Ader", "Von", "Nach"], &zeilen)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Beispiel mit Motor-Blättern und Kabel -W1 (von der Klemmenleiste zum Motor).
    fn mit_motor() -> (Projekt, Kabel) {
        let (mut p, _) = ecad_lib::beispiel::schalter_lampe();
        crate::beispiel_blatt(&mut p).unwrap();
        let k = p.kabel[0].clone();
        (p, k)
    }

    #[test]
    fn beispiel_kabel_hat_vier_adern() {
        let (p, k) = mit_motor();
        let liste = adern(&p, &k);
        assert_eq!(liste.befunde, [], "{liste:?}");
        assert_eq!(liste.belegt, 4);
        let kennungen: Vec<&str> = liste.adern.iter().map(|a| a.kennung.as_str()).collect();
        assert_eq!(kennungen, ["1", "2", "3", "GNYE"]);
        assert!(
            liste.adern[0].von.ends_with(":1") && liste.adern[0].nach.ends_with(":U1"),
            "{liste:?}"
        );
        assert!(liste.adern[3].nach.ends_with(":PE"), "{liste:?}");
    }

    #[test]
    fn zu_wenig_adern_und_ohne_schutzleiter() {
        let (mut p, mut k) = mit_motor();
        k.typ = "LiYY 3x0,75".into();
        aendern(&mut p, &k.kennzeichen.clone(), k.clone()).unwrap();
        let b = adern(&p, &k).befunde;
        assert!(
            b.iter().any(|(w, t)| *w && t.contains("grün-gelbe")),
            "{b:?}"
        );
        k.typ = "2G1,5".into();
        let b = adern(&p, &k).befunde;
        assert!(b.iter().any(|(w, t)| *w && t.contains("nur 2")), "{b:?}");
    }

    #[test]
    fn reserve_adern() {
        let (_, mut k) = mit_motor();
        let (p, _) = mit_motor();
        k.typ = "7G1,5".into();
        let liste = adern(&p, &k);
        assert_eq!(liste.adern.len(), 7);
        assert_eq!(liste.adern.iter().filter(|a| a.von.is_empty()).count(), 3);
        assert_eq!(liste.adern.last().unwrap().kennung, "GNYE");
    }

    #[test]
    fn keine_verbindung_und_unbekannter_typ() {
        let (p, _) = mit_motor();
        let k = Kabel {
            kennzeichen: "-W9".into(),
            typ: "Spezialkabel".into(),
            von: "-X99".into(),
            nach: "-M99".into(),
            ..Kabel::default()
        };
        let b = adern(&p, &k).befunde;
        assert_eq!(b.len(), 2, "{b:?}");
    }

    #[test]
    fn anlegen_aendern_loeschen() {
        let (mut p, _) = mit_motor();
        let neu = Kabel {
            kennzeichen: naechstes(&p),
            ..Kabel::default()
        };
        assert_eq!(neu.kennzeichen, "-W2");
        anlegen(&mut p, neu.clone()).unwrap();
        assert_eq!(
            anlegen(&mut p, neu),
            Err(KabelFehler::Doppelt("-W2".into()))
        );
        let falsch = Kabel {
            kennzeichen: "W3".into(),
            ..Kabel::default()
        };
        assert!(matches!(
            anlegen(&mut p, falsch),
            Err(KabelFehler::KennzeichenFalsch(_))
        ));
        let w1 = p.kabel[0].clone();
        assert_eq!(
            aendern(
                &mut p,
                "-W1",
                Kabel {
                    kennzeichen: "-W2".into(),
                    ..w1
                }
            ),
            Err(KabelFehler::Doppelt("-W2".into()))
        );
        loeschen(&mut p, "-W2").unwrap();
        assert!(loeschen(&mut p, "-W2").is_err());
    }

    #[test]
    fn csv_je_ader_eine_zeile() {
        let (p, _) = mit_motor();
        let csv = als_csv(&p);
        assert_eq!(csv.lines().count(), 1 + 4, "{csv}");
        assert!(csv.lines().nth(4).unwrap().contains(";GNYE;"), "{csv}");
    }
}
