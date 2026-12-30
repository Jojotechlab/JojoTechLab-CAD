//! Eigene Symbole behalten, wenn das Programm neue Symbole mitbringt.

use super::*;

impl Datenbank {
    /// Heißt ein eigenes Symbol so wie ein neues eingebautes, bekommt es den Zusatz
    /// "_eigen", seine Bauteile ziehen mit um. Gibt (alt, neu) zurück.
    ///
    /// Läuft je `runde` nur einmal: Danach kommt ein Symbol mit so einem Namen vom
    /// Programm (z. B. nach einem Katalog-Import).
    pub fn eigene_umbenennen(
        &self,
        runde: &str,
        neue: &[&SymbolDef],
    ) -> Result<Vec<(String, String)>, DbFehler> {
        let umbau = self.verbindung.unchecked_transaction()?;
        umbau.execute_batch("CREATE TABLE IF NOT EXISTS merker (name TEXT PRIMARY KEY)")?;
        if umbau.execute("INSERT OR IGNORE INTO merker (name) VALUES (?1)", [runde])? == 0 {
            return Ok(Vec::new());
        }
        let mut umbenannt = Vec::new();
        for s in neue {
            let Some(mut eigenes) = self.symbol(&s.name)?.filter(|da| da != *s) else {
                continue;
            };
            let belegt = self.symbolnamen()?;
            let mut name = format!("{}_eigen", s.name);
            while belegt.contains(&name) {
                name.push('_');
            }
            eigenes.name = name.clone();
            self.symbol_speichern(&eigenes)?;
            umbau.execute(
                "UPDATE bauteile SET symbol = ?1 WHERE symbol = ?2",
                [&name, &s.name],
            )?;
            umbau.execute("DELETE FROM symbole WHERE name = ?1", [&s.name])?;
            umbenannt.push((s.name.clone(), name));
        }
        umbau.commit()?;
        Ok(umbenannt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eigenes_symbol_geht_nicht_verloren() {
        let db = Datenbank::im_speicher().unwrap();
        db.beispiel_fuellen().unwrap();
        // "wechsler" gibt es jetzt eingebaut, hier ist es aber eine eigene Zeichnung
        let wechsler = db.symbol("wechsler").unwrap().unwrap();
        let mut eigenes = wechsler.clone();
        eigenes.grafik.clear();
        db.symbol_speichern(&eigenes).unwrap();
        let teil = Eintrag {
            bezeichnung: "Mein Relais".into(),
            symbol: "wechsler".into(),
            ..Eintrag::default()
        };
        let id = db.bauteil_speichern(&teil).unwrap();
        let fi = db.symbol("fi_2polig").unwrap().unwrap();
        let neue = [&wechsler, &fi];
        let paar = ("wechsler".to_string(), "wechsler_eigen".to_string());
        let umbenannt = db.eigene_umbenennen("beta2", &neue).unwrap();
        assert_eq!(umbenannt, [paar], "der FI ist schon der eingebaute");
        assert!(db.symbol("wechsler").unwrap().is_none());
        eigenes.name = "wechsler_eigen".into();
        assert_eq!(db.symbol("wechsler_eigen").unwrap(), Some(eigenes.clone()));
        let teil = db.bauteil(id).unwrap().unwrap();
        assert_eq!(teil.symbol, "wechsler_eigen");
        // Nur einmal: Jetzt gehört der Name dem Programm
        eigenes.name = "wechsler".into();
        db.symbol_speichern(&eigenes).unwrap();
        assert_eq!(db.eigene_umbenennen("beta2", &neue).unwrap(), []);
    }
}
