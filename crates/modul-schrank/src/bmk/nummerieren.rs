//! Neu nummerieren und Umbenennen von BMK (ausgelagert aus bmk.rs, unverändert).

use std::collections::BTreeMap;

use super::*;

/// Gezählt wird je (Anlage, Ort, Produkt-Stufen davor, Kennbuchstabe).
type Zaehlgruppe = (Vec<String>, Vec<String>, Vec<String>, String);

/// Eine geplante Änderung beim Nummerieren.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Umbenennung {
    pub bauteil: Id,
    pub alt: String,
    pub neu: String,
}

/// Neu nummerieren: Geräte werden in Lese-Reihenfolge durchgezählt
/// (Blatt für Blatt, auf dem Blatt Spalte für Spalte, also von links nach rechts
/// und in der Spalte von oben nach unten).
///
/// - Gezählt wird je Anlage, Ort und Kennbuchstabe: -K1, -K2 … und -Q1, -Q2 …
/// - Alle Teile eines Geräts (Spule + Kontakte) bekommen die gleiche neue Nummer.
/// - Klemmen behalten ihre Klemmennummer: aus "-X3:5" wird z. B. "-X1:5".
/// - Kennzeichen ohne Nummer (z. B. "-UV") oder falsch geschriebene bleiben.
///
/// Gibt nur den Plan zurück; mit [`anwenden`] wird er ausgeführt.
pub fn nummerieren_plan(projekt: &Projekt) -> Vec<Umbenennung> {
    // 1. Alle Teile in Lese-Reihenfolge
    let mut teile: Vec<(usize, i64, i64, Id, &str)> = Vec::new();
    for (i, blatt) in projekt.blaetter.iter().enumerate() {
        let format = projekt.format_von(blatt.id);
        // Unterbrechungspunkte haben Namen, keine BMK: nicht nummerieren
        for t in blatt
            .bauteile
            .iter()
            .filter(|t| !projekt.ist_unterbrechung(t))
        {
            let p = t.lage.position;
            // Spalte des Rahmens zählt vor der genauen x-Position
            let spalte = format.feld_bei(p).map(|f| f.spalte as i64).unwrap_or(0);
            teile.push((
                i,
                spalte * 1_000_000_000_000 + p.x.0,
                p.y.0,
                t.id,
                &t.kennzeichen,
            ));
        }
    }
    teile.sort_by_key(|&(b, x, y, id, _)| (b, x, y, id));

    // 2. Geräte in dieser Reihenfolge durchzählen
    let mut zaehler: HashMap<Zaehlgruppe, u32> = HashMap::new();
    let mut neue_nummer: HashMap<Bmk, u32> = HashMap::new();
    let mut plan = Vec::new();
    for (_, _, _, id, text) in teile {
        let Ok(bmk) = Bmk::zerlegen(text) else {
            continue;
        };
        let Some((buchstaben, Some(_))) = bmk.geraet() else {
            continue;
        };
        let geraet = bmk.ohne_anschluss();
        let nummer = *neue_nummer.entry(geraet.clone()).or_insert_with(|| {
            let vorne = geraet.produkt[..geraet.produkt.len() - 1].to_vec();
            let z = zaehler
                .entry((geraet.anlage.clone(), geraet.ort.clone(), vorne, buchstaben))
                .or_insert(0);
            *z += 1;
            *z
        });
        let neu = bmk.mit_nummer(nummer).to_string();
        if neu != text {
            plan.push(Umbenennung {
                bauteil: id,
                alt: text.to_string(),
                neu,
            });
        }
    }
    plan
}

/// Umbenennungen ausführen (alle auf einmal, damit sich -K1 ↔ -K2 tauschen können).
/// Schrank-Aufbau, Platine und Kabel gehen mit.
pub fn anwenden(projekt: &mut Projekt, plan: &[Umbenennung]) {
    let neu: HashMap<Id, &str> = plan.iter().map(|u| (u.bauteil, u.neu.as_str())).collect();
    // Geräte, von denen nur ein Teil umbenannt wird (z. B. ein Blatt mit =Anlage):
    // ihr Platz im Schrank bleibt unter dem alten Namen
    let mut bleibt = std::collections::BTreeSet::new();
    for teil in projekt.blaetter.iter_mut().flat_map(|b| &mut b.bauteile) {
        match neu.get(&teil.id) {
            Some(k) => teil.kennzeichen = (*k).to_string(),
            None => {
                bleibt.insert(teil.kennzeichen.clone());
            }
        }
    }
    let einbau: BTreeMap<String, String> = plan
        .iter()
        .filter(|u| !bleibt.contains(&u.alt))
        .map(|u| (u.alt.clone(), u.neu.clone()))
        .collect();
    projekt.einbau_umbenennen(&einbau);
    // Kabel zeigen auf Geräte ("-X5", "-M2"): mit umbenennen
    let geraet = |k: &str| k.split(':').next().unwrap_or(k).to_string();
    let umbenannt: BTreeMap<String, String> = plan
        .iter()
        .map(|u| (geraet(&u.alt), geraet(&u.neu)))
        .collect();
    projekt.kabel_umbenennen(&umbenannt);
}

/// Anlage und Ort vor alle Kennzeichen eines Blatts setzen (z. B. "=A1" und "+S1").
/// Leerer Text = diesen Teil entfernen. Gibt die Umbenennungen zurück (nicht ausgeführt).
/// Falsch geschriebene Kennzeichen bleiben, wie sie sind.
pub fn anlage_ort_plan(
    projekt: &Projekt,
    blatt: Id,
    anlage: &str,
    ort: &str,
) -> Result<Vec<Umbenennung>, BmkFehler> {
    let teil_zerlegen = |text: &str, vz: char| -> Result<Vec<String>, BmkFehler> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(Vec::new());
        }
        let mit = if text.starts_with(vz) {
            text.to_string()
        } else {
            format!("{vz}{text}")
        };
        let b = Bmk::zerlegen(&mit)?;
        Ok(if vz == '=' { b.anlage } else { b.ort })
    };
    let anlage = teil_zerlegen(anlage, '=')?;
    let ort = teil_zerlegen(ort, '+')?;
    let mut plan = Vec::new();
    if let Some(b) = projekt.blatt(blatt) {
        for t in b.bauteile.iter().filter(|t| !projekt.ist_unterbrechung(t)) {
            let Ok(mut bmk) = Bmk::zerlegen(&t.kennzeichen) else {
                continue;
            };
            bmk.anlage = anlage.clone();
            bmk.ort = ort.clone();
            let neu = bmk.to_string();
            if neu != t.kennzeichen {
                plan.push(Umbenennung {
                    bauteil: t.id,
                    alt: t.kennzeichen.clone(),
                    neu,
                });
            }
        }
    }
    Ok(plan)
}

/// Prüft, ob ein Plan Anschlüsse doppelt belegen würde (z. B. zwei Spulen -K1).
/// Gibt die betroffenen Kennzeichen zurück, leer = Plan ist sicher.
pub fn plan_konflikte(projekt: &Projekt, plan: &[Umbenennung]) -> Vec<String> {
    let mut probe = projekt.clone();
    anwenden(&mut probe, plan);
    let mut doppelt: Vec<String> = probe
        .pruefen()
        .into_iter()
        .filter_map(|f| match f {
            ecad_core::Fehler::KennzeichenDoppelt(k) => Some(k),
            _ => None,
        })
        .collect();
    // Nur Konflikte, die der Plan neu erzeugt
    let vorher: Vec<String> = projekt
        .pruefen()
        .into_iter()
        .filter_map(|f| match f {
            ecad_core::Fehler::KennzeichenDoppelt(k) => Some(k),
            _ => None,
        })
        .collect();
    doppelt.retain(|k| !vorher.contains(k));
    doppelt.sort();
    doppelt.dedup();
    doppelt
}
