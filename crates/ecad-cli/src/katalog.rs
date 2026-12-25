//! Hersteller-Kataloge in die Bauteil-Datenbank holen (Befehle und Fenster).
//!
//! ```text
//!  Datei → ecad_io::katalog → Symbol vorschlagen (modul_schrank) → Datenbank
//! ```

use std::collections::BTreeSet;
use std::path::Path;

use ecad_io::katalog::{Ereignis, KatalogArtikel, Optionen};
use ecad_lib::{Datenbank, Eintrag, ImportErgebnis};
use serde_json::{Value, json};

/// Was beim Import herauskam.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Bericht {
    /// Name des Katalogs
    pub name: String,
    pub format: String,
    pub zahlen: ImportErgebnis,
    /// Artikel mit Symbol (lassen sich direkt setzen)
    pub mit_symbol: usize,
    /// Ohne Artikelnummer: nicht übernommen
    pub ohne_nummer: usize,
    /// Symbole oder Footprints aus der Tabelle, die es nicht gibt
    pub unbekannt: BTreeSet<String>,
}

impl Bericht {
    pub fn text(&self) -> String {
        let z = &self.zahlen;
        let mut t = format!(
            "Katalog \"{}\" ({}): {} neu, {} aktualisiert, {} davon mit Symbol.",
            self.name, self.format, z.neu, z.aktualisiert, self.mit_symbol
        );
        if z.eigene > 0 {
            t.push_str(&format!(
                "\n{} gibt es schon als eigenes Bauteil (nicht verändert).",
                z.eigene
            ));
        }
        if self.ohne_nummer > 0 {
            t.push_str(&format!(
                "\n{} ohne Artikelnummer ausgelassen.",
                self.ohne_nummer
            ));
        }
        if !self.unbekannt.is_empty() {
            let namen: Vec<&str> = self.unbekannt.iter().take(5).map(String::as_str).collect();
            t.push_str(&format!(
                "\nSymbol oder Footprint unbekannt ({}): {}",
                self.unbekannt.len(),
                namen.join(", ")
            ));
        }
        t
    }
}

/// Katalog importieren. `weiter` bekommt Anzahl und Anteil (0 bis 1);
/// gibt es `false` zurück, wird abgebrochen und nichts gespeichert.
pub fn importieren(
    db: &Datenbank,
    pfad: &Path,
    optionen: &Optionen,
    weiter: &mut dyn FnMut(usize, f32) -> bool,
) -> Result<Bericht, String> {
    let quelle = pfad
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    symbole_eintragen(db)?;
    let symbole: BTreeSet<String> = db
        .symbolnamen()
        .map_err(|e| e.to_string())?
        .into_iter()
        .collect();
    let footprints: BTreeSet<String> = db
        .footprintnamen()
        .map_err(|e| e.to_string())?
        .into_iter()
        .collect();
    let mut bericht = Bericht::default();
    let mut import = None;
    let mut anzahl = 0;
    ecad_io::katalog::lesen(pfad, optionen, &mut |ereignis| {
        match ereignis {
            Ereignis::Kopf(k) => {
                import = Some(
                    db.katalog_beginnen(&k.name, &k.format, &quelle)
                        .map_err(|e| e.to_string())?,
                );
                (bericht.name, bericht.format) = (k.name, k.format);
            }
            Ereignis::Artikel(a, anteil) => {
                anzahl += 1;
                if anzahl % 200 == 0 && !weiter(anzahl, anteil) {
                    return Err("Import abgebrochen, nichts gespeichert".into());
                }
                if a.nummer.is_empty() {
                    bericht.ohne_nummer += 1;
                    return Ok(true);
                }
                if a.hersteller.is_empty() {
                    return Err(format!(
                        "Bei Artikel {} steht kein Hersteller. Bitte den Hersteller angeben.",
                        a.nummer
                    ));
                }
                let mut e = eintrag(*a);
                for (name, liste) in [(&mut e.symbol, &symbole), (&mut e.footprint, &footprints)] {
                    if !name.is_empty() && !liste.contains(name) {
                        bericht.unbekannt.insert(std::mem::take(name));
                    }
                }
                bericht.mit_symbol += usize::from(!e.symbol.is_empty());
                if let Some(i) = &mut import {
                    i.artikel(&e).map_err(|e| e.to_string())?;
                }
            }
        }
        Ok(true)
    })?;
    let import = import.ok_or("Im Katalog stehen keine Artikel")?;
    if anzahl == bericht.ohne_nummer {
        return Err("Kein Artikel hat eine Artikelnummer, nichts gespeichert".into());
    }
    bericht.zahlen = import.fertig().map_err(|e| e.to_string())?;
    Ok(bericht)
}

/// Schaltschrank-Symbole in die Datenbank holen, damit Artikel darauf zeigen können.
fn symbole_eintragen(db: &Datenbank) -> Result<(), String> {
    let mut p = ecad_core::Projekt::neu("");
    modul_schrank::symbole_hinzufuegen(&mut p);
    for s in p.symbole.values() {
        if db.symbol(&s.name).map_err(|e| e.to_string())?.is_none() {
            db.symbol_speichern(s).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Katalog-Artikel für die Datenbank vorbereiten. Angaben aus der Tabelle gehen
/// vor, sonst kommt der Vorschlag.
fn eintrag(a: KatalogArtikel) -> Eintrag {
    let pole = a
        .merkmale
        .iter()
        .find(|m| m.name == "Polzahl")
        .map(|m| m.wert.clone());
    let v = modul_schrank::katalog::vorschlag(&a.klasse, &a.bezeichnung, pole.as_deref());
    let oder = |wert: String, sonst: &str| {
        if wert.is_empty() {
            sonst.to_string()
        } else {
            wert
        }
    };
    Eintrag {
        symbol: oder(a.symbol, v.symbol),
        kennbuchstabe: oder(a.kennbuchstabe, v.kennbuchstabe),
        bezeichnung: a.bezeichnung,
        hersteller: a.hersteller,
        artikelnummer: a.nummer,
        footprint: a.footprint,
        datenblatt: a.datenblatt,
        beschreibung: a.beschreibung,
        ean: a.ean,
        klasse: a.klasse,
        merkmale: a.merkmale,
        ..Eintrag::default()
    }
}

// ---------- Befehle ----------

/// `ecad db-katalog`: Katalog importieren.
pub fn befehl_import(db: &Datenbank, pfad: &Path, hersteller: &str) -> Result<String, String> {
    let optionen = Optionen {
        hersteller: hersteller.into(),
        spalten: None,
    };
    let b = importieren(db, pfad, &optionen, &mut |_, _| true)?;
    Ok(format!("{}\n", b.text()))
}

/// `ecad db-kataloge`: Liste der Kataloge.
pub fn befehl_liste(db: &Datenbank) -> Result<(String, Value), String> {
    let liste = db.kataloge().map_err(|e| e.to_string())?;
    let mut t = String::from("  Id  Artikel  Importiert  Format       Name\n");
    for k in &liste {
        t.push_str(&format!(
            "{:>4}  {:>7}  {}  {:<12} {}\n",
            k.id, k.artikel, k.importiert, k.format, k.name
        ));
    }
    t.push_str(&format!("{} Katalog(e)\n", liste.len()));
    let wert = liste
        .iter()
        .map(|k| {
            json!({
                "id": k.id, "name": k.name, "format": k.format, "quelle": k.quelle,
                "importiert": k.importiert, "artikel": k.artikel,
            })
        })
        .collect();
    Ok((t, Value::Array(wert)))
}

/// `ecad db-katalog-loeschen`: Katalog mit allen Artikeln entfernen.
pub fn befehl_loeschen(db: &Datenbank, id: &str) -> Result<String, String> {
    let id: i64 = id
        .parse()
        .map_err(|_| format!("Id \"{id}\" ist keine Zahl"))?;
    let liste = db.kataloge().map_err(|e| e.to_string())?;
    let k = liste
        .iter()
        .find(|k| k.id == id)
        .ok_or_else(|| format!("Katalog {id} gibt es nicht (siehe ecad db-kataloge)"))?;
    let n = db.katalog_loeschen(id).map_err(|e| e.to_string())?;
    Ok(format!("Katalog \"{}\" gelöscht ({n} Artikel)\n", k.name))
}

#[cfg(test)]
mod tests;
