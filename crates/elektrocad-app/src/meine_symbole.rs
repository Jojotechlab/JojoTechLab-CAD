//! "Meine Symbole": eigene Symbole aus der Datenbank, in jedem Projekt da.
//!
//! Eigen = Symbol in der Datenbank, dessen Name nicht eingebaut ist.
//! Beim Setzen kommt das Symbol ins Projekt, die Plan-Datei bleibt also vollständig.

use super::*;

/// Eingebaut erst seit 1.0.0-beta.2: Ein eigenes Symbol kann schon so heißen.
const NEU_IN_BETA_2: [&str; 28] = [
    "ausschalter_kontakt",
    "bewegungsmelder",
    "bewegungsmelder_kontakt",
    "durchlauferhitzer_4polig",
    "fi_2polig",
    "fi_4polig",
    "frequenzumrichter",
    "herd_5polig",
    "kleinsteuerung",
    "klingel",
    "klingel_2polig",
    "kreuzschalter_kontakt",
    "leuchte_3polig",
    "ls_2polig",
    "ls_4polig",
    "magnetventil",
    "motor_6",
    "naeherungsschalter",
    "rauchmelder",
    "schluesselschalter",
    "serienschalter_kontakt",
    "sps_aus8",
    "sps_ein8",
    "steckdose_3polig",
    "stecker_3polig",
    "wahlschalter",
    "wechselschalter_kontakt",
    "wechsler",
];

/// Eigene Symbole umbenennen, wenn es ihren Namen jetzt eingebaut gibt. Sonst wären
/// sie aus "Meine Symbole" verschwunden. Gibt eine Meldung zurück, wenn etwas war.
pub(crate) fn namen_frei_machen(db: &ecad_lib::Datenbank) -> Option<String> {
    let neue: Vec<_> = NEU_IN_BETA_2
        .iter()
        .filter_map(|n| vorschau::eingebaut(n))
        .collect();
    let umbenannt = match db.eigene_umbenennen("symbole-beta2", &neue) {
        Ok(liste) => liste,
        Err(e) => return Some(e.to_string()),
    };
    let paare: Vec<String> = umbenannt
        .iter()
        .map(|(alt, neu)| format!("\"{alt}\" heißt jetzt \"{neu}\""))
        .collect();
    let text = "Diese Namen gibt es jetzt auch eingebaut. Dein eigenes Symbol";
    (!paare.is_empty()).then(|| format!("{text} {}", paare.join(", ")))
}

/// Eigene Symbole aus der Datenbank (Zwischenspeicher).
#[derive(Default)]
pub(crate) struct MeineSymbole {
    pub(crate) liste: BTreeMap<String, ecad_core::SymbolDef>,
    geladen: bool,
    pub(crate) meldung: Option<String>,
}

impl ElektroCadApp {
    /// Liste aus der Datenbank holen (nur beim ersten Mal).
    pub(crate) fn meine_symbole_laden(&mut self) {
        if self.meine.geladen {
            return;
        }
        self.meine.geladen = true;
        self.db_oeffnen();
        let Some(db) = &self.db else {
            self.meine.meldung = self.db_meldung.clone();
            return;
        };
        self.meine.liste.clear();
        match db.symbolnamen() {
            Ok(namen) => {
                for n in namen.iter().filter(|n| vorschau::eingebaut(n).is_none()) {
                    match db.symbol(n) {
                        Ok(Some(s)) => {
                            self.meine.liste.insert(n.clone(), s);
                        }
                        Ok(None) => {}
                        Err(e) => self.meine.meldung = Some(format!("\"{n}\": {e}")),
                    }
                }
            }
            Err(e) => self.meine.meldung = Some(e.to_string()),
        }
    }

    /// Symbol für alle Projekte speichern. Gibt die Meldung zurück.
    pub(crate) fn meine_symbole_speichern(&mut self, symbol: &ecad_core::SymbolDef) -> String {
        let name = &symbol.name;
        // Eingebaute Namen werden beim Start wieder überschrieben: nicht erlauben
        if vorschau::eingebaut(name).is_some() {
            return format!(
                "\"{name}\" ist ein eingebautes Symbol. Bitte einen anderen Namen eingeben."
            );
        }
        self.db_oeffnen();
        let Some(db) = &self.db else {
            return "Datenbank nicht geöffnet".into();
        };
        match db.symbol_speichern(symbol) {
            Ok(()) => {
                self.db_symbole.remove(name);
                self.meine.geladen = false; // Liste neu holen
                format!("\"{name}\" gespeichert: links unter ⚡ Symbole, in jedem Projekt")
            }
            Err(e) => e.to_string(),
        }
    }

    /// Symbol aus "Meine Symbole" löschen. Pläne behalten ihre eigene Kopie.
    pub(crate) fn meine_symbole_loeschen(&mut self, name: &str) {
        let Some(db) = &self.db else {
            return;
        };
        self.meine.meldung = Some(match db.symbol_loeschen(name) {
            Ok(_) => {
                self.db_symbole.remove(name);
                self.meine.geladen = false;
                format!("\"{name}\" gelöscht")
            }
            Err(e) => e.to_string(),
        });
    }

    /// Eigenes Symbol ins Projekt holen, wenn es dort fehlt. `false` = nicht möglich.
    pub(crate) fn meine_ins_projekt(&mut self, name: &str) -> bool {
        if self.projekt.symbole.contains_key(name) {
            return true;
        }
        let Some(s) = self.meine.liste.get(name).cloned() else {
            return false;
        };
        let vorher = self.projekt.clone();
        match self.projekt.symbol_hinzufuegen(s) {
            Ok(()) => {
                self.verlauf.merken(&vorher);
                self.geaendert = true;
                true
            }
            Err(e) => {
                self.meine.meldung = Some(e.to_string());
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eigenes(name: &str) -> ecad_core::SymbolDef {
        ecad_core::SymbolDef {
            name: name.into(),
            ..vorschau::eingebaut("lampe").unwrap().clone()
        }
    }

    fn app() -> ElektroCadApp {
        let mut app = ElektroCadApp::neu();
        let db = ecad_lib::Datenbank::im_speicher().unwrap();
        db.beispiel_fuellen().unwrap();
        app.db = Some(db);
        app
    }

    #[test]
    fn im_neuen_projekt_da_und_setzbar() {
        let mut app = app();
        app.meine_symbole_laden();
        assert!(app.meine.liste.is_empty(), "eingebaute sind keine eigenen");
        app.meine_symbole_speichern(&eigenes("meine_lampe"));
        // Neues Projekt: Symbol ist nicht drin, aber in der Liste
        app.projekt = datei::leeres_projekt();
        app.meine_symbole_laden();
        assert!(!app.projekt.symbole.contains_key("meine_lampe"));
        assert!(app.meine.liste.contains_key("meine_lampe"));
        // Wählen holt es ins Projekt
        app.symbol_waehlen("meine_lampe");
        assert_eq!(app.symbol_wahl, "meine_lampe");
        assert!(app.projekt.symbole.contains_key("meine_lampe"));
        assert!(app.geaendert);
    }

    #[test]
    fn bearbeiten_ohne_projekt() {
        let mut app = app();
        app.meine_symbole_speichern(&eigenes("meine_lampe"));
        app.meine_symbole_laden();
        app.symbol_bearbeiten("meine_lampe");
        assert!(app.sym.offen);
        assert_eq!(app.sym.symbol.name, "meine_lampe");
    }

    #[test]
    fn eingebauter_name_geht_nicht() {
        let mut app = app();
        let vorher = app.db.as_ref().unwrap().symbol("lampe").unwrap();
        let mut s = eigenes("lampe");
        s.kennbuchstabe = "Z".into();
        assert!(app.meine_symbole_speichern(&s).contains("anderen Namen"));
        assert_eq!(app.db.as_ref().unwrap().symbol("lampe").unwrap(), vorher);
    }

    #[test]
    fn eigenes_behaelt_seinen_platz_neben_dem_neuen() {
        let mut app = app();
        // Aus einer älteren Version: eigene Klingel, damals war der Name noch frei
        let mut klingel = eigenes("klingel");
        klingel.kennbuchstabe = "Z".into();
        let db = app.db.as_ref().unwrap();
        db.symbol_speichern(&klingel).unwrap();
        let meldung = namen_frei_machen(db).unwrap();
        assert!(meldung.contains("klingel_eigen"), "{meldung}");
        assert_eq!(namen_frei_machen(db), None, "nur einmal");
        app.meine_symbole_laden();
        assert_eq!(app.meine.liste["klingel_eigen"].kennbuchstabe, "Z");
        for n in NEU_IN_BETA_2 {
            assert!(vorschau::eingebaut(n).is_some(), "{n}");
        }
    }

    #[test]
    fn loeschen_laesst_den_plan_ganz() {
        let mut app = app();
        app.meine_symbole_speichern(&eigenes("meine_lampe"));
        app.meine_symbole_laden();
        app.symbol_waehlen("meine_lampe");
        app.meine_symbole_loeschen("meine_lampe");
        app.meine_symbole_laden();
        assert!(app.meine.liste.is_empty());
        assert!(app.projekt.symbole.contains_key("meine_lampe"));
    }
}
