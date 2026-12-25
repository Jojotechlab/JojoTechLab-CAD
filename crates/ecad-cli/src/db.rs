//! Befehle für die Bauteil-Datenbank (`bauteile.db`).

use std::path::Path;

use ecad_lib::{Datenbank, Eintrag, Suche};
use serde_json::{Value, json};

fn oeffnen(pfad: &Path) -> Result<Datenbank, String> {
    Datenbank::oeffnen(pfad).map_err(|e| format!("{}: {e}", pfad.display()))
}

/// Nur vorhandene Datei öffnen (sonst würde SQLite still eine leere anlegen).
fn vorhandene(pfad: &Path) -> Result<Datenbank, String> {
    if !pfad.exists() {
        return Err(format!(
            "{} gibt es nicht (neu anlegen mit: ecad db-neu {})",
            pfad.display(),
            pfad.display()
        ));
    }
    oeffnen(pfad)
}

fn als_json(e: &Eintrag) -> Value {
    json!({
        "id": e.id,
        "bezeichnung": e.bezeichnung,
        "hersteller": e.hersteller,
        "artikelnummer": e.artikelnummer,
        "kennbuchstabe": e.kennbuchstabe,
        "symbol": e.symbol,
        "footprint": e.footprint,
        "datenblatt": e.datenblatt,
        "beschreibung": e.beschreibung,
        "ean": e.ean,
        "klasse": e.klasse,
        "merkmale": e.merkmale,
        "katalog": e.katalog,
    })
}

/// Neue Datenbank mit Grundsymbolen und Beispiel-Bauteilen.
pub fn neu(pfad: &Path) -> Result<String, String> {
    if pfad.exists() {
        return Err(format!(
            "{} gibt es schon (wird nicht überschrieben)",
            pfad.display()
        ));
    }
    let db = oeffnen(pfad)?;
    db.beispiel_fuellen().map_err(|e| e.to_string())?;
    let (s, b) = db.anzahl().map_err(|e| e.to_string())?;
    Ok(format!(
        "Datenbank angelegt: {} ({s} Symbole, {b} Beispiel-Bauteile)\n\
         Hinweis: Die Beispiel-Bauteile sind ausgedacht.\n",
        pfad.display()
    ))
}

/// So viele Treffer zeigt `db-suchen` höchstens (Kataloge haben oft 100.000 Artikel).
const MAX_TREFFER: usize = 200;

/// Suchen: alle Wörter müssen vorkommen. Ohne Wörter = alle.
pub fn suchen(pfad: &Path, text: &str) -> Result<(String, Value), String> {
    let db = vorhandene(pfad)?;
    let suche = Suche {
        text: text.into(),
        grenze: MAX_TREFFER,
        ..Suche::default()
    };
    let gefunden = db.suchen_mit(&suche).map_err(|e| e.to_string())?;
    let treffer = gefunden.liste;
    let mut t = String::new();
    t.push_str("  Id  Kb  Bezeichnung                           Hersteller      Artikel\n");
    for e in &treffer {
        t.push_str(&format!(
            "{:>4}  {:<2}  {:<37} {:<15} {}\n",
            e.id.unwrap_or_default(),
            e.kennbuchstabe,
            e.bezeichnung,
            e.hersteller,
            e.artikelnummer
        ));
    }
    t.push_str(&format!("{} Treffer", gefunden.gesamt));
    if gefunden.gesamt > treffer.len() {
        t.push_str(&format!(
            ", gezeigt werden die ersten {}. Mehr Wörter grenzen ein.",
            treffer.len()
        ));
    }
    t.push('\n');
    Ok((t, Value::Array(treffer.iter().map(als_json).collect())))
}

/// Ein Bauteil ganz zeigen.
pub fn zeigen(pfad: &Path, id: &str) -> Result<(String, Value), String> {
    let db = vorhandene(pfad)?;
    let id: i64 = id
        .parse()
        .map_err(|_| format!("Id \"{id}\" ist keine Zahl"))?;
    let e = db
        .bauteil(id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("Bauteil {id} gibt es nicht"))?;
    let leer = |s: &str| {
        if s.is_empty() {
            "-".to_string()
        } else {
            s.to_string()
        }
    };
    let mut t = format!(
        "Bauteil {id}\n  Bezeichnung:   {}\n  Hersteller:    {}\n  Artikelnummer: {}\n  \
         Kennbuchstabe: {}\n  Symbol:        {}\n  Footprint:     {}\n  Datenblatt:    {}\n  \
         Beschreibung:  {}\n  EAN:           {}\n  Klasse:        {}\n",
        e.bezeichnung,
        leer(&e.hersteller),
        leer(&e.artikelnummer),
        leer(&e.kennbuchstabe),
        leer(&e.symbol),
        leer(&e.footprint),
        leer(&e.datenblatt),
        leer(&e.beschreibung),
        leer(&e.ean),
        leer(&e.klasse),
    );
    for m in &e.merkmale {
        t.push_str(&format!("  - {}: {}\n", m.name, m.wert_text()));
    }
    Ok((t, als_json(&e)))
}

/// KiCad-Symbole in die Datenbank übernehmen (gleicher Name = aktualisieren).
pub fn kicad(pfad: &Path, quelle: &Path) -> Result<String, String> {
    let db = vorhandene(pfad)?;
    let import = ecad_io::kicad_sym::datei_importieren(quelle)?;
    let mut t = String::new();
    for s in &import.symbole {
        db.symbol_speichern(s).map_err(|e| e.to_string())?;
        t.push_str(&format!("  + {}\n", s.name));
    }
    for h in &import.hinweise {
        t.push_str(&format!("  Hinweis: {h}\n"));
    }
    t.push_str(&format!(
        "{} Symbol(e) in der Datenbank gespeichert.\n\
         Lizenz: {} (bei Weitergabe der Datenbank Quelle nennen)\n",
        import.symbole.len(),
        ecad_io::kicad_sym::KICAD_LIZENZ
    ));
    Ok(t)
}

/// Befehle rund um Hersteller-Kataloge: `w` = Befehl, Datenbank, weitere Angaben.
pub fn katalog(w: &[&str], json: bool) -> Result<crate::Ausgabe, String> {
    use crate::{Ausgabe, bericht, katalog};
    let anzahl = match w[0] {
        "db-katalog" => 3..=4,
        "db-kataloge" => 2..=2,
        _ => 3..=3,
    };
    if !anzahl.contains(&w.len()) {
        return Err("Anzahl der Angaben passt nicht (siehe ecad --help)".into());
    }
    let db = vorhandene(Path::new(w[1]))?;
    match w[0] {
        "db-katalog" => {
            let hersteller = w.get(3).copied().unwrap_or_default();
            katalog::befehl_import(&db, Path::new(w[2]), hersteller).map(Ausgabe::ok)
        }
        "db-kataloge" => Ok(bericht(json, katalog::befehl_liste(&db)?)),
        _ => katalog::befehl_loeschen(&db, w[2]).map(Ausgabe::ok),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neu_suchen_zeigen() {
        let o = std::env::temp_dir().join(format!("ecad-cli-db-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&o);
        std::fs::create_dir_all(&o).unwrap();
        let pfad = o.join("bauteile.db");
        assert!(
            suchen(&pfad, "").is_err(),
            "fehlende Datei nicht still anlegen"
        );
        assert!(neu(&pfad).unwrap().contains("9 Beispiel-Bauteile"));
        assert!(neu(&pfad).is_err());
        let (text, wert) = suchen(&pfad, "taster").unwrap();
        assert!(text.contains("Drucktaster grün"), "{text}");
        assert_eq!(wert.as_array().unwrap().len(), 1);
        let id = wert[0]["id"].to_string();
        let (text, _) = zeigen(&pfad, &id).unwrap();
        assert!(text.contains("Artikelnummer: BSP-DT-G"), "{text}");
        assert!(zeigen(&pfad, "999").is_err());
        assert!(zeigen(&pfad, "abc").is_err());
    }
}
