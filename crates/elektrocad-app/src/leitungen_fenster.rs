//! Fenster "Leitungen": Verbindungsnummern, Farben vorschlagen, Verdrahtungsliste, CSV.

use eframe::egui;

use modul_schrank::leitungen;

use crate::gemerkt::Gemerkt;
use crate::tabelle::Tabelle;

/// Je Befund: Blatt-Nummer und Text
type Befunde = Vec<(usize, String)>;

/// Zustand des Fensters.
#[derive(Default)]
pub struct LeitungenFenster {
    pub offen: bool,
    pub meldung: Option<String>,
    /// Befunde und Verdrahtungsliste
    liste: Gemerkt<(Befunde, Vec<leitungen::Verbindung>)>,
    tabelle: Tabelle,
}

impl LeitungenFenster {
    pub fn neu() -> LeitungenFenster {
        LeitungenFenster {
            offen: std::env::var("ELEKTROCAD_LEITUNGEN").is_ok(),
            ..Default::default()
        }
    }
}

impl super::ElektroCadApp {
    pub(crate) fn leitungen_fenster(&mut self, ctx: &egui::Context) {
        let mut offen = self.leitungen.offen;
        egui::Window::new("Leitungen (Verdrahtung)")
            .open(&mut offen)
            .default_width(720.0)
            .show(ctx, |ui| self.leitungen_zeigen(ui));
        self.leitungen.offen = offen;
    }

    fn leitungen_zeigen(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui
                .button("Nummern vergeben")
                .on_hover_text("Nur Leitungen ohne Nummer: Potenzial (L1, 24V+) oder Blatt.n")
                .clicked()
            {
                let vorher = self.projekt.clone();
                let n = leitungen::nummerieren(&mut self.projekt, false);
                self.nach_aenderung(vorher, n, "Nummern");
            }
            if ui
                .button("Alle neu nummerieren")
                .on_hover_text("Überschreibt auch vorhandene Nummern")
                .clicked()
            {
                let vorher = self.projekt.clone();
                let n = leitungen::nummerieren(&mut self.projekt, true);
                self.nach_aenderung(vorher, n, "Nummern");
            }
            if ui
                .button("Farben vorschlagen")
                .on_hover_text(
                    "Nur leere Farben: PE grün-gelb, N blau, L1–L3 schwarz, 24 V dunkelblau",
                )
                .clicked()
            {
                let vorher = self.projekt.clone();
                let n = leitungen::farben_setzen(&mut self.projekt);
                self.nach_aenderung(vorher, n, "Farben");
            }
            if ui.button("Als CSV speichern").clicked() {
                self.leitungen.meldung = Some(self.csv_speichern("leitungen"));
            }
        });
        if let Some(m) = &self.leitungen.meldung {
            ui.label(m);
        }
        let nummer = self.plan_nummer();
        let gerechnet = self.leitungen.liste.holen(nummer, || {
            self.netz_speicher.aktualisieren(&self.projekt);
            let netze = self.netz_speicher.listen();
            (
                leitungen::pruefen_mit(&self.projekt, netze),
                leitungen::verdrahtungsliste_mit(&self.projekt, netze),
            )
        });
        let (befunde, liste) = &*gerechnet;
        for (blatt, text) in befunde {
            ui.colored_label(ui.visuals().warn_fg_color, format!("Blatt {blatt}: {text}"));
        }
        ui.separator();
        egui::ScrollArea::vertical()
            .max_height(420.0)
            .show(ui, |ui| {
                let kopf = ["Blatt", "Nummer", "Anschlüsse", "mm²", "Farbe"];
                let zelle = |ui: &mut egui::Ui, z: usize, s: usize| {
                    let v = &liste[z];
                    match s {
                        0 => ui.label(v.blatt.to_string()),
                        1 => ui.monospace(&v.nummer),
                        2 => ui.label(v.anschluesse.join(" / ")),
                        3 => ui.label(&v.querschnitt),
                        _ => ui.label(&v.farbe),
                    };
                };
                self.leitungen.tabelle.zeigen(ui, &kopf, liste.len(), zelle);
            });
        ui.weak("Farben nur als Vorschlag (DIN EN 60204-1). Festlegen muss die Elektrofachkraft.");
    }

    /// Nach Nummern/Farben: Rückgängig merken und Meldung setzen.
    fn nach_aenderung(&mut self, vorher: ecad_core::Projekt, anzahl: usize, was: &str) {
        if anzahl > 0 {
            self.verlauf.merken(&vorher);
            self.geaendert = true;
        }
        self.leitungen.meldung = Some(format!("{was}: {anzahl} Leitungen geändert."));
    }
}
