//! `blatt_lesen`: ein Blatt so beschreiben, dass Claude darauf zeichnen kann:
//! Bauteile mit Pin-Positionen, Leitungen, Schienen, Blattgröße (alles in mm).

use ecad_core::Projekt;
use serde_json::{Value, json};

/// Blatt `nr` (1 …) als JSON.
pub fn blatt(p: &Projekt, nr: usize) -> Result<Value, String> {
    let b = nr
        .checked_sub(1)
        .and_then(|i| p.blaetter.get(i))
        .ok_or_else(|| format!("Blatt {nr} gibt es nicht ({} Blätter)", p.blaetter.len()))?;
    let f = p.format_von(b.id);
    let bereich = f.zeichenbereich();
    let pt = |q: ecad_core::Punkt| json!([q.x.als_mm(), q.y.als_mm()]);
    let bauteile: Vec<Value> = b
        .bauteile
        .iter()
        .map(|t| {
            let pins: serde_json::Map<String, Value> = p
                .pins_von(t)
                .iter()
                .filter_map(|n| p.pin_position(t, n).map(|q| (n.to_string(), pt(q))))
                .collect();
            let mut v = json!({
                "kennzeichen": t.kennzeichen,
                "symbol": t.symbol,
                "position": pt(t.lage.position),
                "pins": pins
            });
            if let Some(fu) = &t.funktion {
                v["funktion"] = json!(fu);
            }
            if let Some(w) = t.wert() {
                v["wert"] = json!(w);
            }
            v
        })
        .collect();
    let leitungen: Vec<Value> = b
        .leitungen
        .iter()
        .map(|l| {
            let mut v = json!({"punkte": l.punkte.iter().map(|q| pt(*q)).collect::<Vec<_>>()});
            if !l.nummer.is_empty() {
                v["nummer"] = json!(l.nummer);
            }
            v
        })
        .collect();
    let schienen: Vec<Value> = b
        .schienen
        .iter()
        .map(|s| json!({"potenzial": s.potenzial, "y": s.y.als_mm(), "von": s.von.als_mm(), "bis": s.bis.als_mm()}))
        .collect();
    Ok(json!({
        "blatt": nr,
        "name": b.name,
        "papier_mm": [f.breite.als_mm(), f.hoehe.als_mm()],
        "zeichenbereich_mm": [pt(bereich.min), pt(bereich.max)],
        "hinweis": "Pins auf Raster 2,5 mm legen. Leitung verbindet nur, wenn ihr ENDE auf einem Pin, einer Leitung oder Schiene liegt.",
        "bauteile": bauteile,
        "leitungen": leitungen,
        "schienen": schienen
    }))
}
