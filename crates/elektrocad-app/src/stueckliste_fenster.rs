//! Fenster "Stückliste": alle Bauteile des Projekts (alle Module), CSV speichern.

use std::path::PathBuf;

use eframe::egui;

use ecad_core::stueckliste as sl;

use crate::gemerkt::Gemerkt;
use crate::tabelle::Tabelle;

/// Zustand des Fensters.
#[derive(Default)]
pub struct StuecklisteFenster {
    pub offen: bool,
    /// Ergebnis vom letzten Speichern
    pub meldung: Option<String>,
    pub(crate) liste: Gemerkt<Vec<sl::Position>>,
    pub(crate) tabelle: Tabelle,
}

/// Ordner für Exporte: ELEKTROCAD_EXPORT, sonst ~/Dokumente/JojoTechLab CAD
/// (bzw. ~/Documents/…, Windows: %USERPROFILE%\Documents\…).
/// Ein alter Ordner "ElektroCAD" gilt weiter.
pub fn export_ordner() -> Option<PathBuf> {
    let env = |n: &str| {
        std::env::var_os(n)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    if let Some(p) = env("ELEKTROCAD_EXPORT") {
        return Some(p);
    }
    let heim = env("HOME").or_else(|| env("USERPROFILE"))?;
    // Deutsches Linux nutzt oft "Dokumente"
    let dokumente = ["Dokumente", "Documents"]
        .iter()
        .map(|n| heim.join(n))
        .find(|p| p.is_dir())
        .unwrap_or_else(|| heim.join("Documents"));
    Some(ecad_format::ordner::NORMAL.in_ordner(&dokumente))
}

/// Dateiname aus dem Projektnamen, z. B. "Beispiel: Licht" → "Beispiel_Licht-stueckliste.csv".
pub(crate) fn dateiname(projekt: &str, liste: &str) -> String {
    let sauber: String = projekt
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let sauber = sauber.trim_matches('_');
    let sauber = if sauber.is_empty() { "projekt" } else { sauber };
    format!("{sauber}-{liste}.csv")
}

impl super::ElektroCadApp {
    pub(crate) fn stueckliste_fenster(&mut self, ctx: &egui::Context) {
        let mut offen = self.stueck.offen;
        egui::Window::new("Stückliste (alle Module)")
            .open(&mut offen)
            .default_width(760.0)
            .show(ctx, |ui| self.stueckliste_zeigen(ui));
        self.stueck.offen = offen;
    }

    fn stueckliste_zeigen(&mut self, ui: &mut egui::Ui) {
        let nummer = self.plan_nummer();
        let rechnen = || sl::stueckliste(&self.projekt);
        let liste = self.stueck.liste.holen(nummer, rechnen);
        let fehlt: usize = liste
            .iter()
            .filter(|p| p.artikel.is_none())
            .map(|p| p.menge)
            .sum();
        ui.horizontal(|ui| {
            ui.label(format!("{} Positionen", liste.len()));
            if fehlt > 0 {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    format!("· {fehlt} Teile ohne Artikel"),
                );
            }
        });
        let mut wahl = None;
        egui::ScrollArea::vertical()
            .max_height(420.0)
            .show(ui, |ui| {
                let kopf = [
                    "Pos",
                    "Menge",
                    "Bezeichnung",
                    "Hersteller",
                    "Artikelnr.",
                    "Kennzeichen",
                ];
                let zelle = |ui: &mut egui::Ui, z: usize, s: usize| {
                    let p = &liste[z];
                    let artikel = p.artikel.as_ref();
                    let mut bezeichnung = || {
                        let mut t = egui::RichText::new(p.bezeichnung());
                        if artikel.is_none() {
                            t = t.color(ui.visuals().warn_fg_color);
                        }
                        let an = self.mehr.artikel.geraete == p.kennzeichen;
                        let r = ui.selectable_label(an, t);
                        if r.clicked() {
                            wahl = Some(z);
                        }
                        r
                    };
                    match s {
                        0 => ui.label(p.pos.to_string()),
                        1 => ui.label(p.menge.to_string()),
                        2 => bezeichnung(),
                        3 => ui.label(artikel.map_or("", |a| &a.hersteller)),
                        4 => ui.label(artikel.map_or("", |a| &a.artikelnummer)),
                        _ => ui.label(p.kennzeichen.join(", ")),
                    };
                };
                self.stueck.tabelle.zeigen(ui, &kopf, liste.len(), zelle);
            });
        if let Some(z) = wahl {
            self.position_waehlen(&liste[z]);
            self.db_oeffnen();
        }
        ui.separator();
        self.artikel_zuweisen_zeigen(ui);
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Als CSV speichern:");
            let csv: [(&str, &str); 3] = [
                ("stueckliste", "Stückliste"),
                ("stromkreise", "Stromkreise"),
                ("raeume", "Räume"),
            ];
            for (art, anzeige) in csv {
                if ui.button(anzeige).clicked() {
                    self.stueck.meldung = Some(self.csv_speichern(art));
                }
            }
        });
        if let Some(m) = &self.stueck.meldung {
            ui.label(m);
        }
        ui.weak("CSV mit „;“ getrennt: öffnet sich direkt in Excel oder LibreOffice.");
    }

    /// Eine Liste als CSV in den Export-Ordner schreiben. Gibt die Meldung zurück.
    pub(crate) fn csv_speichern(&self, art: &str) -> String {
        let text = match art {
            "stromkreise" => modul_haus::verteiler::als_csv(&self.projekt),
            "raeume" => modul_haus::raeume::als_csv(&self.projekt),
            "verknuepfung" => modul_haus::verknuepfung::als_csv(&self.projekt),
            "leitungen" => modul_schrank::leitungen::als_csv(&self.projekt),
            "kabel" => modul_schrank::kabel::als_csv(&self.projekt),
            "aufbau" => modul_schrank::aufbau::als_csv(&self.projekt),
            "querverweise" => modul_schrank::querverweise::als_csv(
                &modul_schrank::querverweise::uebersicht(&self.projekt),
            ),
            "klemmen" => {
                modul_schrank::klemmen::als_csv(&modul_schrank::klemmen::klemmenplan(&self.projekt))
            }
            _ => sl::als_csv(&sl::stueckliste(&self.projekt)),
        };
        self.text_speichern(art, &text)
    }

    /// Fertigen CSV-Text in den Export-Ordner schreiben. Gibt die Meldung zurück.
    pub(crate) fn text_speichern(&self, art: &str, text: &str) -> String {
        let Some(ordner) = export_ordner() else {
            return "Kein Ordner zum Speichern gefunden.".into();
        };
        let pfad = ordner.join(dateiname(&self.projekt.name, art));
        match std::fs::create_dir_all(&ordner).and_then(|_| std::fs::write(&pfad, text)) {
            Ok(()) => format!("Gespeichert: {}", pfad.display()),
            Err(e) => format!("Fehler: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dateiname_ist_sauber() {
        assert_eq!(
            dateiname("Beispiel: Licht", "stueckliste"),
            "Beispiel__Licht-stueckliste.csv"
        );
        assert_eq!(dateiname("", "raeume"), "projekt-raeume.csv");
    }
}
