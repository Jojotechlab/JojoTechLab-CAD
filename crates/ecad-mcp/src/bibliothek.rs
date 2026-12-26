//! Symbol-Bibliothek für den MCP-Server: Symbole aus dem Plan und alle
//! eingebauten Symbole (Grund, Schaltschrank, Haus, Basteln).

use std::collections::BTreeMap;

use ecad_core::{Projekt, SymbolDef};
use serde_json::{Value, json};

/// Alle eingebauten Symbole, nach Name (erster gewinnt).
pub fn eingebaut() -> BTreeMap<String, SymbolDef> {
    let mut alle = BTreeMap::new();
    let quellen = ecad_lib::grundsymbole()
        .into_iter()
        .chain(modul_schrank::symbole::schranksymbole())
        .chain(modul_haus::haussymbole());
    for s in quellen {
        alle.entry(s.name.clone()).or_insert(s);
    }
    alle
}

/// Symbol im Plan oder in der Bibliothek suchen. Aus der Bibliothek wird es
/// in den Plan übernommen. Ergebnis: Name des Symbols im Plan.
pub fn bereitstellen(projekt: &mut Projekt, name: &str) -> Result<(), String> {
    if projekt.symbole.contains_key(name) {
        return Ok(());
    }
    let s = eingebaut()
        .remove(name)
        .ok_or_else(|| format!("Symbol \"{name}\" gibt es nicht (siehe symbole_finden)"))?;
    projekt.symbol_hinzufuegen(s).map_err(|e| e.to_string())
}

/// Ein Symbol als JSON für Claude: Name, Kennbuchstabe, Art, Pins in mm.
fn als_json(s: &SymbolDef, herkunft: &str) -> Value {
    let pins: Vec<Value> = s
        .pins
        .iter()
        .map(|p| json!({"pin": p.nummer, "x": p.position.x.als_mm(), "y": p.position.y.als_mm()}))
        .collect();
    json!({
        "symbol": s.name,
        "kennbuchstabe": s.kennbuchstabe,
        "art": format!("{:?}", s.art).to_lowercase(),
        "ansicht": if s.einpolig { "grundriss (einpolig)" } else { "stromlaufplan" },
        "herkunft": herkunft,
        "pins": pins
    })
}

/// Symbole suchen (Name, Art oder Kennbuchstabe). Leer = alle.
pub fn suchen(projekt: Option<&Projekt>, suche: &str) -> Value {
    let s = suche.trim().to_lowercase();
    let passt = |d: &SymbolDef| {
        s.is_empty()
            || d.name.to_lowercase().contains(&s)
            || format!("{:?}", d.art).to_lowercase().contains(&s)
            || d.kennbuchstabe.to_lowercase() == s
    };
    let mut treffer = Vec::new();
    let mut gesehen = std::collections::BTreeSet::new();
    if let Some(p) = projekt {
        for d in p.symbole.values().filter(|d| passt(d)) {
            gesehen.insert(d.name.clone());
            treffer.push(als_json(d, "plan"));
        }
    }
    for d in eingebaut().values().filter(|d| passt(d)) {
        if gesehen.insert(d.name.clone()) {
            treffer.push(als_json(d, "bibliothek"));
        }
    }
    Value::Array(treffer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bibliothek_hat_grundsymbole() {
        let b = eingebaut();
        for n in ["spule", "schliesser", "klemme", "motor", "steckdose"] {
            assert!(b.contains_key(n), "{n}");
        }
    }

    #[test]
    fn bereitstellen_holt_aus_bibliothek() {
        let mut p = Projekt::neu("t");
        bereitstellen(&mut p, "spule").unwrap();
        assert!(p.symbole.contains_key("spule"));
        assert!(bereitstellen(&mut p, "gibtsnicht").is_err());
    }

    #[test]
    fn suche_findet_spule() {
        let v = suchen(None, "spule");
        let l = v.as_array().unwrap();
        assert!(
            l.iter()
                .any(|s| s["symbol"] == "spule" && s["pins"][0]["pin"] == "A1")
        );
    }
}
