//! Zum Ausdrucken: Sicherungsplan für die Verteilertür und Prüfprotokoll.
//!
//! ⚠ Sicherheitsrelevant: Messen, Bewerten und Unterschreiben macht immer eine
//! Elektrofachkraft. Die Grenzwerte hier sind nur Hinweise (Orientierung:
//! DIN VDE 0100-600), es gilt die Norm.

use ecad_core::blattbild::Blattbild;
use ecad_core::{Projekt, Stromkreis};

use crate::nennstrom::nennstrom;
use crate::tabelle::Tabelle;

/// Sicherungsplan für die Tür: große Schrift, nur das Wichtige.
pub fn sicherungsplan(projekt: &Projekt, datum: &str) -> Vec<Blattbild> {
    let zeilen = projekt.stromkreise.iter().map(|k| {
        vec![
            k.name.clone(),
            k.bezeichnung.clone(),
            k.raum.clone(),
            k.schutz.clone(),
            k.rcd.clone(),
        ]
    });
    Tabelle {
        titel: "Sicherungsplan",
        kopf: vec![format!("{}   Stand: {datum}", projekt.name)],
        spalten: &[
            ("Nr.", 16.0),
            ("Stromkreis", 74.0),
            ("Raum", 40.0),
            ("Sicherung", 22.0),
            ("RCD", 28.0),
        ],
        zeilen: zeilen.collect(),
        fuss: vec!["Änderungen nur durch eine Elektrofachkraft.".into()],
        quer: false,
        zeilenhoehe: 9.0,
    }
    .seiten()
}

/// Prüfprotokoll mit Messwerten; leere Felder zum Ausfüllen von Hand.
pub fn pruefprotokoll(projekt: &Projekt, datum: &str) -> Vec<Blattbild> {
    let zeilen = projekt.stromkreise.iter().map(|k| {
        let m = &k.messung;
        vec![
            k.name.clone(),
            k.bezeichnung.clone(),
            k.leitung.clone(),
            k.schutz.clone(),
            m.r_pe.clone(),
            m.r_iso.clone(),
            m.z_s.clone(),
            k.rcd.clone(),
            m.rcd_ms.clone(),
            m.u_b.clone(),
            m.bemerkung.clone(),
        ]
    });
    Tabelle {
        titel: "Prüfprotokoll (Entwurf)",
        kopf: vec![
            format!("Anlage: {}   Ausdruck: {datum}", projekt.name),
            "Besichtigen:  [  ] Schutzmaßnahmen   [  ] Leitungen   [  ] Beschriftung   \
             [  ] Hauptpotentialausgleich   [  ] Drehfeld rechts"
                .into(),
            "Messgerät: ______________________   Netzform: ______   Prüfer: ______________________"
                .into(),
        ],
        spalten: &[
            ("Nr.", 13.0),
            ("Stromkreis", 52.0),
            ("Leitung", 34.0),
            ("Schutz", 16.0),
            ("R PE Ohm", 18.0),
            ("R ISO MOhm", 21.0),
            ("Z S Ohm", 17.0),
            ("RCD", 26.0),
            ("t A ms", 14.0),
            ("U B V", 14.0),
            ("Bemerkung", 42.0),
        ],
        zeilen: zeilen.collect(),
        fuss: vec![
            "Kein gültiges Protokoll ohne Messung und Unterschrift einer Elektrofachkraft.".into(),
            String::new(),
            "Ort, Datum: ______________________      Unterschrift: ______________________".into(),
        ],
        quer: true,
        zeilenhoehe: 7.5,
    }
    .seiten()
}

/// Messwert lesen: "0,35", ">500" oder "12 ms".
fn wert(text: &str) -> Option<f64> {
    let t: String = text
        .trim()
        .trim_start_matches(['>', '<', '=', '≥', '≤', ' '])
        .chars()
        .take_while(|c| c.is_ascii_digit() || matches!(c, ',' | '.'))
        .collect();
    t.replace(',', ".").parse().ok()
}

/// Größte Schleifenimpedanz, bei der der LS sofort auslöst (230 V).
fn z_grenze(schutz: &str) -> Option<f64> {
    let faktor = match schutz.trim().to_uppercase().chars().next()? {
        'B' => 5.0,
        'C' => 10.0,
        'D' => 20.0,
        _ => return None,
    };
    Some(230.0 / (faktor * f64::from(nennstrom(schutz)?)))
}

/// Auffällige Messwerte eines Stromkreises (nur Hinweise).
pub fn hinweise(k: &Stromkreis) -> Vec<String> {
    let mut v = Vec::new();
    let m = &k.messung;
    let mut dazu = |t: String| v.push(format!("{}: {}", k.name, t.replace('.', ",")));
    if let Some(r) = wert(&m.r_iso).filter(|r| *r < 1.0) {
        dazu(format!("R ISO {r} MΩ ist kleiner als 1 MΩ"));
    }
    if let (Some(z), Some(grenze)) = (wert(&m.z_s), z_grenze(&k.schutz)) {
        // Beim Messen ist die Leitung kalt: üblich sind 2/3 des Grenzwerts
        if z > grenze * 2.0 / 3.0 {
            let rcd = if k.rcd.trim().is_empty() {
                ""
            } else {
                " (Abschaltung nur über den RCD)"
            };
            dazu(format!(
                "Z S {z} Ω ist zu hoch für {}, Richtwert höchstens {:.2} Ω{rcd}",
                k.schutz,
                grenze * 2.0 / 3.0
            ));
        }
    }
    if let Some(t) = wert(&m.rcd_ms).filter(|t| *t > 300.0) {
        dazu(format!("RCD braucht {t} ms, höchstens 300 ms"));
    }
    if let Some(u) = wert(&m.u_b).filter(|u| *u > 50.0) {
        dazu(format!("Berührungsspannung {u} V ist über 50 V"));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hinweise_bei_schlechten_werten() {
        let mut k = Stromkreis::neu("F1", "Küche");
        k.schutz = "B16".into();
        k.messung.r_iso = ">500".into();
        k.messung.z_s = "0,8".into();
        k.messung.rcd_ms = "28 ms".into();
        assert!(hinweise(&k).is_empty(), "{:?}", hinweise(&k));
        k.messung.r_iso = "0,3".into();
        // B16: 230 / 80 = 2,87 Ω, davon 2/3 = 1,92 Ω
        k.messung.z_s = "2,1".into();
        k.messung.rcd_ms = "410".into();
        let h = hinweise(&k);
        assert_eq!(h.len(), 3, "{h:?}");
        assert!(h[1].contains("1,92"), "{h:?}");
    }

    #[test]
    fn viele_kreise_gehen_auf_weitere_seiten() {
        let mut p = Projekt::neu("T");
        assert_eq!(sicherungsplan(&p, "1.1.").len(), 1);
        for i in 0..40 {
            p.stromkreis_anlegen(Stromkreis::neu(format!("F{}", i + 1), "Licht"))
                .unwrap();
        }
        assert_eq!(sicherungsplan(&p, "1.1.").len(), 2);
        assert_eq!(pruefprotokoll(&p, "1.1.").len(), 3);
    }
}
