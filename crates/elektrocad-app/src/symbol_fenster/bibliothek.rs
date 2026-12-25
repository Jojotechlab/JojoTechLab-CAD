//! Symbol-Bibliothek: alle (oder nur eigene) Symbole als Datei speichern und wieder laden.

use std::collections::BTreeMap;
use std::path::PathBuf;

use ecad_format::symbole as bib;

use super::*;

/// Was im Menü "Bibliothek" gewählt wurde.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BibAktion {
    Speichern,
    Laden,
}

/// Eingebaute Symbole (Grund-, Haus-, Schaltschrank-Symbole) nach Namen.
fn eingebaute() -> BTreeMap<String, SymbolDef> {
    let mut alle = crate::datei::leeres_projekt().symbole;
    for s in modul_schrank::schranksymbole() {
        alle.entry(s.name.clone()).or_insert(s);
    }
    alle.into_iter().collect()
}

/// Dateiauswahl. Für Tests und Screenshots: Pfad aus ELEKTROCAD_SYMBOL_BIB (ohne Dialog).
fn pfad_waehlen(speichern: bool) -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("ELEKTROCAD_SYMBOL_BIB").filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(p));
    }
    let d = rfd::FileDialog::new().add_filter("JojoTechLab-CAD-Symbole", &[bib::DATEIENDUNG]);
    if speichern {
        d.set_file_name("meine_symbole.json")
            .save_file()
            .map(crate::datei::mit_endung)
    } else {
        d.pick_file()
    }
}

impl SymbolEditor {
    /// Menü "Bibliothek ⏷" im Kopf des Symbol-Editors.
    pub(super) fn bibliothek_menue(&mut self, ui: &mut egui::Ui) -> Option<BibAktion> {
        let mut aktion = None;
        ui.menu_button("Bibliothek ⏷", |ui| {
            ui.checkbox(&mut self.nur_eigene, "Nur eigene Symbole")
                .on_hover_text("Ohne die eingebauten Symbole (außer du hast sie geändert)");
            if ui.button("Symbole speichern …").clicked() {
                aktion = Some(BibAktion::Speichern);
                ui.close();
            }
            ui.separator();
            ui.checkbox(&mut self.ersetzen, "Gleiche Namen ersetzen")
                .on_hover_text("Aus: vorhandene Symbole bleiben, wie sie sind");
            if ui.button("Symbole laden …").clicked() {
                aktion = Some(BibAktion::Laden);
                ui.close();
            }
        })
        .response
        .on_hover_text("Symbole als Datei speichern oder in dieses Projekt laden");
        aktion
    }
}

impl crate::ElektroCadApp {
    /// Bibliothek speichern oder laden (nach dem Fenster, wegen Dateidialog).
    pub(super) fn symbol_bibliothek(&mut self, aktion: BibAktion) {
        let Some(pfad) = pfad_waehlen(aktion == BibAktion::Speichern) else {
            return; // abgebrochen
        };
        let name = crate::datei::kurzname(&pfad);
        self.sym.meldung = Some(match aktion {
            BibAktion::Speichern => {
                let eingebaut = eingebaute();
                let liste: Vec<&SymbolDef> = self
                    .projekt
                    .symbole
                    .values()
                    .filter(|s| !self.sym.nur_eigene || eingebaut.get(&s.name) != Some(*s))
                    .collect();
                let anzahl = liste.len();
                match bib::speichern(liste, &pfad) {
                    Ok(()) => format!("{anzahl} Symbole in \"{name}\" gespeichert"),
                    Err(f) => format!("Speichern fehlgeschlagen: {f}"),
                }
            }
            BibAktion::Laden => match bib::laden(&pfad) {
                Ok(symbole) => {
                    let vorher = self.projekt.clone();
                    let u = bib::uebernehmen(&mut self.projekt, symbole, self.sym.ersetzen);
                    if !u.neu.is_empty() || !u.ersetzt.is_empty() {
                        self.verlauf.merken(&vorher);
                        self.geaendert = true;
                    }
                    format!("\"{name}\": {}", u.meldung())
                }
                Err(f) => format!("Laden fehlgeschlagen: {f}"),
            },
        });
    }
}
