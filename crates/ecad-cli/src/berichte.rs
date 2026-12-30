//! Berichte zum Lesen: Übersicht, Netze, Klemmen, Kontakte.
//! Jeder Bericht gibt es als Text (für Menschen) und als JSON (für Programme/Claude).

use ecad_core::{Bauteil, Geraete, Projekt, SymbolArt, klemmenleisten, netzliste};
use serde_json::{Value, json};

/// Seitenverweis eines Bauteils, z. B. "2.C3".
fn adresse(projekt: &Projekt, blatt_index: usize, teil: &Bauteil) -> String {
    let blatt = &projekt.blaetter[blatt_index];
    projekt
        .format_von(blatt.id)
        .feld_bei(teil.lage.position)
        .map(|f| ecad_core::seitenverweis(blatt_index + 1, f))
        .unwrap_or_else(|| format!("{}.?", blatt_index + 1))
}

fn art_name(art: SymbolArt) -> &'static str {
    match art {
        SymbolArt::Allgemein => "Allgemein",
        SymbolArt::Spule => "Spule",
        SymbolArt::Schliesser => "Schließer",
        SymbolArt::Oeffner => "Öffner",
        SymbolArt::Klemme => "Klemme",
        SymbolArt::Unterbrechung => "Unterbrechung",
    }
}

/// Übersicht: Projektname, Blätter, Anzahl Bauteile/Leitungen.
pub fn info(projekt: &Projekt) -> (String, Value) {
    let mut text = format!("Projekt: {}\n", projekt.name);
    let mut blaetter = Vec::new();
    for (i, b) in projekt.blaetter.iter().enumerate() {
        text.push_str(&format!(
            "  Blatt {}: {:<14} {:>3} Bauteile, {:>3} Leitungen, {:>2} Schienen\n",
            i + 1,
            b.name,
            b.bauteile.len(),
            b.leitungen.len(),
            b.schienen.len()
        ));
        blaetter.push(json!({
            "nummer": i + 1,
            "name": b.name,
            "bauteile": b.bauteile.len(),
            "leitungen": b.leitungen.len(),
            "schienen": b.schienen.len(),
        }));
    }
    let potenziale: Vec<&str> = projekt.potenziale.iter().map(|p| p.name.as_str()).collect();
    text.push_str(&format!("Symbole: {}\n", projekt.symbole.len()));
    text.push_str(&format!("Potenziale: {}\n", potenziale.join(", ")));
    let wert = json!({
        "name": projekt.name,
        "blaetter": blaetter,
        "symbole": projekt.symbole.len(),
        "potenziale": potenziale,
    });
    (text, wert)
}

/// Netzliste aller Blätter.
pub fn netze(projekt: &Projekt) -> (String, Value) {
    let mut text = String::new();
    let mut liste = Vec::new();
    for (i, b) in projekt.blaetter.iter().enumerate() {
        let Some(n) = netzliste(projekt, b.id) else {
            continue;
        };
        text.push_str(&format!("Blatt {}: {}\n", i + 1, b.name));
        for zeile in n.als_text().lines() {
            text.push_str(&format!("  {zeile}\n"));
        }
        let netze: Vec<Value> = n
            .netze
            .iter()
            .map(|netz| {
                json!({
                    "name": netz.name,
                    "anschluesse": netz.anschluesse.iter().map(|a| a.to_string()).collect::<Vec<_>>(),
                    "potenziale": netz.namen(),
                })
            })
            .collect();
        liste.push(json!({
            "blatt": i + 1,
            "name": b.name,
            "netze": netze,
            "offen": n.offene_pins.iter().map(|a| a.to_string()).collect::<Vec<_>>(),
        }));
    }
    (text, Value::Array(liste))
}

/// Klemmenplan aller Leisten.
pub fn klemmen(projekt: &Projekt) -> (String, Value) {
    let mut text = String::new();
    let mut wert = serde_json::Map::new();
    for (leiste, klemmen) in klemmenleisten(projekt) {
        text.push_str(&format!("{leiste}\n"));
        text.push_str("  Nr    Ort     Ziel 1         Ziel 2\n");
        let mut zeilen = Vec::new();
        for k in &klemmen {
            let offen = |z: &str| {
                if z.is_empty() {
                    "(offen)".to_string()
                } else {
                    z.to_string()
                }
            };
            text.push_str(&format!(
                "  {:<5} {:<7} {:<14} {}\n",
                k.nummer,
                k.verweis,
                offen(&k.ziel_1),
                offen(&k.ziel_2)
            ));
            zeilen.push(json!({
                "nummer": k.nummer,
                "ort": k.verweis,
                "ziel_1": k.ziel_1,
                "ziel_2": k.ziel_2,
            }));
        }
        wert.insert(leiste, Value::Array(zeilen));
    }
    if text.is_empty() {
        text.push_str("Keine Klemmen im Plan.\n");
    }
    (text, Value::Object(wert))
}

/// Kontaktspiegel aller Spulen.
pub fn kontakte(projekt: &Projekt) -> (String, Value) {
    let mut text = String::new();
    let mut liste = Vec::new();
    let geraete = Geraete::neu(projekt);
    for (i, b) in projekt.blaetter.iter().enumerate() {
        for teil in &b.bauteile {
            let ist_spule = projekt
                .symbole
                .get(&teil.symbol)
                .is_some_and(|s| s.art == SymbolArt::Spule);
            if !ist_spule {
                continue;
            }
            let ort = adresse(projekt, i, teil);
            text.push_str(&format!("{} (Spule auf {ort})\n", teil.kennzeichen));
            let spiegel = geraete.kontaktspiegel(teil.id);
            if spiegel.is_empty() {
                text.push_str("  (keine Kontakte)\n");
            }
            for k in &spiegel {
                text.push_str(&format!(
                    "  {:<7} {:<10} {}\n",
                    k.pins,
                    art_name(k.art),
                    k.verweis
                ));
            }
            liste.push(json!({
                "kennzeichen": teil.kennzeichen,
                "ort": ort,
                "kontakte": spiegel.iter().map(|k| json!({
                    "pins": k.pins,
                    "art": art_name(k.art),
                    "ort": k.verweis,
                })).collect::<Vec<_>>(),
            }));
        }
    }
    if text.is_empty() {
        text.push_str("Keine Spulen im Plan.\n");
    }
    (text, Value::Array(liste))
}

/// Verteilerplan (Hausinstallation): alle Stromkreise mit Verbrauchern.
pub fn stromkreise(projekt: &Projekt) -> (String, Value) {
    let (zeilen, ohne) = modul_haus::verteiler::verteilerplan(projekt);
    let liste: Vec<Value> = zeilen
        .iter()
        .map(|z| {
            json!({
                "name": z.kreis.name,
                "bezeichnung": z.kreis.bezeichnung,
                "schutz": z.kreis.schutz,
                "rcd": z.kreis.rcd,
                "leitung": z.kreis.leitung,
                "raum": z.kreis.raum,
                "steckdosen": z.steckdosen,
                "leuchten": z.leuchten,
                "schalter": z.schalter,
                "geraete": z.geraete,
                "bauteile": z.bauteile,
            })
        })
        .collect();
    let wert = json!({ "stromkreise": liste, "ohne_stromkreis": ohne });
    (modul_haus::verteiler::als_text(projekt), wert)
}

/// Räume im Grundriss mit Fläche und Inhalt.
pub fn raeume(projekt: &Projekt) -> (String, Value) {
    let liste: Vec<Value> = modul_haus::raeume::raeume(projekt)
        .iter()
        .map(|r| {
            json!({
                "blatt": r.blatt,
                "name": r.raum.name,
                "flaeche_m2": (r.flaeche * 100.0).round() / 100.0,
                "steckdosen": r.steckdosen,
                "leuchten": r.leuchten,
                "schalter": r.schalter,
                "bauteile": r.bauteile,
            })
        })
        .collect();
    (modul_haus::raeume::als_text(projekt), Value::Array(liste))
}

/// Stückliste des ganzen Projekts.
pub fn stueckliste(projekt: &Projekt) -> (String, Value) {
    use ecad_core::stueckliste as sl;
    let liste = sl::stueckliste(projekt);
    let werte: Vec<Value> = liste
        .iter()
        .map(|p| {
            let a = p.artikel.clone().unwrap_or_default();
            json!({
                "pos": p.pos,
                "menge": p.menge,
                "bezeichnung": p.bezeichnung(),
                "wert": p.wert,
                "hersteller": a.hersteller,
                "artikelnummer": a.artikelnummer,
                "artikel_fehlt": p.artikel.is_none(),
                "kennzeichen": p.kennzeichen,
                "blaetter": p.blaetter,
            })
        })
        .collect();
    (sl::als_text(&liste), json!({ "stueckliste": werte }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stromkreise_im_haus_beispiel() {
        let (mut p, _) = ecad_lib::beispiel::schalter_lampe();
        modul_haus::beispiel_blatt(&mut p).unwrap();
        let (text, wert) = stromkreise(&p);
        assert!(text.starts_with("Kreis"), "{text}");
        assert_eq!(wert["stromkreise"].as_array().unwrap().len(), 3);
        assert_eq!(wert["stromkreise"][0]["schutz"], "B16");
    }

    #[test]
    fn info_zaehlt_blaetter() {
        let (p, _) = ecad_lib::beispiel::schalter_lampe();
        let (text, wert) = info(&p);
        assert!(text.contains("Blatt 3: Hauptstrom"), "{text}");
        assert_eq!(wert["blaetter"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn kontakte_zeigt_spiegel() {
        let (p, _) = ecad_lib::beispiel::schalter_lampe();
        let (text, wert) = kontakte(&p);
        assert!(text.starts_with("-K1 (Spule auf 2."), "{text}");
        assert_eq!(wert[0]["kontakte"].as_array().unwrap().len(), 4);
        assert_eq!(wert[0]["kontakte"][3]["pins"], "13/14");
    }

    #[test]
    fn klemmen_und_netze() {
        let (p, _) = ecad_lib::beispiel::schalter_lampe();
        let (text, wert) = klemmen(&p);
        assert!(text.starts_with("-X1\n"), "{text}");
        assert_eq!(wert["-X1"].as_array().unwrap().len(), 3);
        let (text, wert) = netze(&p);
        assert!(text.contains("Blatt 1: Licht"), "{text}");
        assert_eq!(wert.as_array().unwrap().len(), 3);
    }

    #[test]
    fn stueckliste_ueber_alle_module() {
        let (mut p, _) = ecad_lib::beispiel::schalter_lampe();
        modul_haus::beispiel_blatt(&mut p).unwrap();
        let (text, wert) = stueckliste(&p);
        assert!(text.starts_with("Pos"), "{text}");
        let liste = wert["stueckliste"].as_array().unwrap();
        // Schaltschrank-Teile (-K…) und Haus-Teile (-X…) in einer Liste
        let alle: Vec<String> = liste
            .iter()
            .flat_map(|p| p["kennzeichen"].as_array().unwrap().clone())
            .map(|k| k.as_str().unwrap().to_string())
            .collect();
        assert!(alle.iter().any(|k| k.starts_with("-K")), "{alle:?}");
        assert!(alle.iter().any(|k| k == "-UV1"), "{alle:?}");
    }
}
