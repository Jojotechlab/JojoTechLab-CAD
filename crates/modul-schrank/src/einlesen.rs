//! Klemmen und Kabel aus einer CSV-Datei einlesen (Excel: „CSV, Trennzeichen getrennt“).
//!
//! ```text
//!  Leiste;Klemme;Funktion          Kabel;Typ;Von;Nach;Länge
//!  -X1;1;Motor U1                  -W1;ÖLFLEX 4G1,5;-X1;-M1;10 m
//! ```
//! Die Spalten werden am Kopf erkannt, die Reihenfolge ist egal.

use ecad_core::{Kabel, Lage, Projekt, Punkt};

/// Ergebnis: neu angelegt, geändert, Fehler je Zeile.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bericht {
    pub neu: usize,
    pub geaendert: usize,
    pub fehler: Vec<String>,
}

struct Tabelle {
    kopf: Vec<String>,
    zeilen: Vec<Vec<String>>,
}

impl Tabelle {
    fn lesen(text: &str) -> Result<Tabelle, String> {
        let text = text.trim_start_matches('\u{feff}');
        let kopfzeile = text.lines().next().unwrap_or("");
        let zaehlen = |c: char| kopfzeile.matches(c).count();
        let trenner = [';', '\t', ','].into_iter().max_by_key(|c| zaehlen(*c));
        let mut zeilen = zerlegen(text, trenner.unwrap_or(';')).into_iter();
        let kopf = zeilen.next().ok_or("Die Datei ist leer.")?;
        Ok(Tabelle {
            kopf: kopf.iter().map(|k| k.trim().to_lowercase()).collect(),
            zeilen: zeilen
                .filter(|z| z.iter().any(|f| !f.trim().is_empty()))
                .collect(),
        })
    }

    fn spalte(&self, namen: &[&str]) -> Option<usize> {
        self.kopf.iter().position(|k| namen.contains(&k.as_str()))
    }
}

fn feld(zeile: &[String], spalte: Option<usize>) -> String {
    let text = spalte.and_then(|s| zeile.get(s));
    text.map(|t| t.trim().to_string()).unwrap_or_default()
}

/// CSV mit Anführungszeichen zerlegen.
fn zerlegen(text: &str, trenner: char) -> Vec<Vec<String>> {
    let (mut zeilen, mut zeile, mut feld) = (Vec::new(), Vec::new(), String::new());
    let mut drin = false;
    let mut zeichen = text.chars().peekable();
    while let Some(c) = zeichen.next() {
        match c {
            '"' if drin && zeichen.peek() == Some(&'"') => {
                zeichen.next();
                feld.push('"');
            }
            '"' => drin = !drin,
            '\r' if !drin => {}
            '\n' if !drin => {
                zeile.push(std::mem::take(&mut feld));
                zeilen.push(std::mem::take(&mut zeile));
            }
            c if c == trenner && !drin => zeile.push(std::mem::take(&mut feld)),
            c => feld.push(c),
        }
    }
    if !feld.is_empty() || !zeile.is_empty() {
        zeile.push(feld);
        zeilen.push(zeile);
    }
    zeilen
}

/// Kennzeichen mit Minus davor.
fn bmk(t: String) -> String {
    if t.is_empty() || t.starts_with(['-', '=', '+']) {
        t
    } else {
        format!("-{t}")
    }
}

/// Kabel einlesen: neue anlegen, vorhandene ändern (leere Felder bleiben, wie sie sind).
pub fn kabel(projekt: &mut Projekt, text: &str) -> Result<Bericht, String> {
    let t = Tabelle::lesen(text)?;
    let name = t.spalte(&["kabel", "kennzeichen", "bmk", "name"]);
    if name.is_none() {
        return Err("Spalte „Kabel“ fehlt.".into());
    }
    let spalten = [
        t.spalte(&["typ", "kabeltyp"]),
        t.spalte(&["von", "quelle"]),
        t.spalte(&["nach", "ziel"]),
        t.spalte(&["länge", "laenge"]),
    ];
    // Eine Aderliste hat je Kabel viele Zeilen und Ader-Enden statt Geräte
    let adern = t.spalte(&["ader"]).is_some();
    let mut b = Bericht::default();
    let mut fertig = std::collections::BTreeSet::new();
    for (i, z) in t.zeilen.iter().enumerate() {
        let k = bmk(feld(z, name));
        if adern && !fertig.insert(k.clone()) {
            continue;
        }
        let [typ, mut von, mut nach, laenge] = spalten.map(|s| feld(z, s));
        if adern {
            for ende in [&mut von, &mut nach] {
                *ende = ende.split(':').next().unwrap_or("").replace("Reserve", "");
            }
        }
        let alt = projekt.kabel.iter().find(|x| x.kennzeichen == k).cloned();
        let da = alt.is_some();
        let alt = alt.unwrap_or_default();
        let oder = |neu: String, alt: String| if neu.is_empty() { alt } else { neu };
        let neu = Kabel {
            kennzeichen: k.clone(),
            typ: oder(typ, alt.typ),
            von: oder(bmk(von), alt.von),
            nach: oder(bmk(nach), alt.nach),
            laenge: oder(laenge, alt.laenge),
        };
        let ok = if da {
            crate::kabel::aendern(projekt, &k, neu)
        } else {
            crate::kabel::anlegen(projekt, neu)
        };
        match ok {
            Ok(()) if da => b.geaendert += 1,
            Ok(()) => b.neu += 1,
            Err(e) => b.fehler.push(format!("Zeile {}: {e}", i + 2)),
        }
    }
    Ok(b)
}

/// Klemmen einlesen: Funktion eintragen. Fehlende Klemmen kommen auf ein neues Blatt.
pub fn klemmen(projekt: &mut Projekt, text: &str) -> Result<Bericht, String> {
    let t = Tabelle::lesen(text)?;
    let (leiste, nummer, funktion) = (
        t.spalte(&["leiste", "klemmenleiste", "klemmleiste"]),
        t.spalte(&["klemme", "nummer", "nr", "nr."]),
        t.spalte(&["funktion", "bezeichnung", "beschreibung", "text"]),
    );
    if nummer.is_none() {
        return Err("Spalte „Klemme“ fehlt.".into());
    }
    crate::symbole_hinzufuegen(projekt);
    let mut b = Bericht::default();
    let mut blatt = None;
    let mut letzte = String::new();
    for (i, z) in t.zeilen.iter().enumerate() {
        let nr = feld(z, nummer);
        // Leiste steht oft nur in der ersten Zeile, oder "X1:3" in einem Feld
        let (l, nr) = match nr.split_once(':') {
            Some((l, n)) => (l.to_string(), n.to_string()),
            None => (feld(z, leiste), nr),
        };
        if !l.is_empty() {
            letzte = bmk(l);
        }
        if nr.is_empty() || letzte.is_empty() {
            b.fehler
                .push(format!("Zeile {}: Leiste oder Nummer fehlt", i + 2));
            continue;
        }
        let k = format!("{letzte}:{nr}");
        let da = projekt.bauteil(&k).map(|t| t.id);
        let id = match da {
            Some(id) => id,
            None => {
                let platz = b.neu as i64;
                // 20 Klemmen je Reihe, 4 Reihen je Blatt
                let blatt = match blatt {
                    Some(id) if platz % 80 != 0 => id,
                    _ => {
                        let id = projekt.blatt_anlegen("Klemmen (eingelesen)");
                        blatt = Some(id);
                        id
                    }
                };
                let p = projekt.format_von(blatt).zeichenbereich().min;
                let ort = p + Punkt::mm(15 + 10 * (platz % 20), 20 + 30 * (platz % 80 / 20));
                let lage = Lage::bei(ort.auf_raster(ecad_core::Laenge::mm_f(2.5)));
                match projekt.bauteil_setzen(blatt, "klemme", &k, lage) {
                    Ok(id) => id,
                    Err(e) => {
                        b.fehler.push(format!("Zeile {}: {e}", i + 2));
                        continue;
                    }
                }
            }
        };
        let f = feld(z, funktion);
        if !f.is_empty() {
            let _ = projekt.funktion_setzen(id, &f);
        }
        if da.is_some() {
            b.geaendert += 1;
        } else {
            b.neu += 1;
        }
    }
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kabel_und_klemmen_aus_csv() {
        let mut p = Projekt::neu("T");
        crate::beispiel_blatt(&mut p).unwrap();
        let text = "\u{feff}Nach;Kabel;Typ\r\n-B1;W2;\"NYM-J 3×1,5\"\r\n;-W1;ÖLFLEX 7G1,5\r\n";
        let b = kabel(&mut p, text).unwrap();
        assert_eq!((b.neu, b.geaendert, b.fehler.len()), (1, 1, 0), "{b:?}");
        assert_eq!(p.kabel[0].typ, "ÖLFLEX 7G1,5");
        assert_eq!(p.kabel[0].nach, "-M1", "leeres Feld ändert nichts");
        // Die eigene Ausgabe lässt sich wieder einlesen
        let vorher = p.kabel.clone();
        let csv = crate::kabel::als_csv(&p);
        assert!(kabel(&mut p, &csv).unwrap().fehler.is_empty());
        assert_eq!(p.kabel, vorher);

        let b = klemmen(
            &mut p,
            "Leiste,Klemme,Funktion\nX1,1,Motor U1\n,9,Reserve\n",
        )
        .unwrap();
        assert_eq!((b.neu, b.geaendert), (1, 1), "{b:?}");
        assert_eq!(
            p.bauteil("-X1:1").unwrap().funktion.as_deref(),
            Some("Motor U1")
        );
        assert!(p.bauteil("-X1:9").is_some());
        assert!(p.pruefen().is_empty());
        assert!(kabel(&mut p, "a;b\n1;2").is_err());
    }
}
