//! Fenster "Footprints": Liste links, große Vorschau rechts,
//! darunter Daten und die Pin-Pad-Zuordnung zu einem Symbol.

use eframe::egui;

use ecad_core::{Footprint, pinbelegung};

use crate::footprint_bild::{Ebenen, footprint_bild};

/// Zustand des Fensters.
#[derive(Default)]
pub struct FootprintFenster {
    pub offen: bool,
    /// Alle Footprints (aus der Datenbank oder eingebaut)
    pub liste: Vec<Footprint>,
    /// Name des gewählten Footprints
    pub wahl: String,
    pub suche: String,
    /// Symbol für die Pin-Pad-Zuordnung ("" = keins)
    pub symbol: String,
    pub ebenen: Ebenen,
}

impl FootprintFenster {
    /// ELEKTROCAD_FOOTPRINT=Name öffnet das Fenster (für Screenshots),
    /// ELEKTROCAD_FOOTPRINT_SYMBOL=Symbol wählt das Symbol dazu.
    pub fn neu() -> FootprintFenster {
        let wahl = std::env::var("ELEKTROCAD_FOOTPRINT").ok();
        FootprintFenster {
            offen: wahl.is_some(),
            wahl: wahl.unwrap_or_default(),
            symbol: std::env::var("ELEKTROCAD_FOOTPRINT_SYMBOL").unwrap_or_default(),
            ..FootprintFenster::default()
        }
    }

    /// Fenster öffnen und einen Footprint wählen.
    pub fn zeigen(&mut self, name: &str, symbol: &str) {
        self.offen = true;
        self.wahl = name.to_string();
        self.symbol = symbol.to_string();
    }
}

/// Zahl in mm mit Komma, ohne unnötige Nullen ("0,8", "2,54").
fn mm(wert: f64) -> String {
    let t = format!("{wert:.2}");
    let t = t.trim_end_matches('0').trim_end_matches('.');
    t.replace('.', ",")
}

/// Sortierschlüssel: Zahlen im Namen werden als Zahl verglichen.
fn natuerlich(name: &str) -> Vec<(String, u64)> {
    let mut teile = Vec::new();
    let mut text = String::new();
    let mut zahl = String::new();
    for c in name.chars() {
        if c.is_ascii_digit() {
            zahl.push(c);
        } else {
            if !zahl.is_empty() {
                teile.push((std::mem::take(&mut text), zahl.parse().unwrap_or(0)));
                zahl.clear();
            }
            text.push(c.to_ascii_lowercase());
        }
    }
    teile.push((text, zahl.parse().unwrap_or(0)));
    teile
}

impl super::ElektroCadApp {
    /// Footprints laden: aus der Datenbank, sonst die eingebauten.
    fn footprints_laden(&mut self) {
        self.db_oeffnen();
        let mut liste = Vec::new();
        if let Some(db) = &self.db {
            for n in db.footprintnamen().unwrap_or_default() {
                if let Ok(Some(fp)) = db.footprint(&n) {
                    liste.push(fp);
                }
            }
        }
        if liste.is_empty() {
            liste = modul_platine::grundfootprints();
        }
        // Natürlich sortieren: DIP-8 vor DIP-14
        liste.sort_by_key(|f| natuerlich(&f.name));
        self.fp.liste = liste;
        if !self.fp.liste.iter().any(|f| f.name == self.fp.wahl) {
            self.fp.wahl = self.fp.liste[0].name.clone();
        }
    }

    pub(crate) fn footprint_fenster(&mut self, ctx: &egui::Context) {
        if !self.fp.offen {
            return;
        }
        if self.fp.liste.is_empty() {
            self.footprints_laden();
        }
        let mut offen = self.fp.offen;
        egui::Window::new("Footprints")
            .open(&mut offen)
            .default_size([860.0, 600.0])
            .show(ctx, |ui| {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(190.0);
                        self.footprint_liste(ui);
                    });
                    ui.separator();
                    ui.vertical(|ui| self.footprint_anzeige(ui));
                });
            });
        self.fp.offen = offen;
    }

    /// Linke Spalte: Suche und Liste.
    fn footprint_liste(&mut self, ui: &mut egui::Ui) {
        ui.add(
            egui::TextEdit::singleline(&mut self.fp.suche)
                .hint_text("Suchen, z. B. dip")
                .desired_width(180.0),
        );
        let suche = self.fp.suche.to_lowercase();
        egui::ScrollArea::vertical()
            .id_salt("fp_liste")
            .max_height(520.0)
            .show(ui, |ui| {
                for f in &self.fp.liste {
                    let text = format!("{} {}", f.name, f.beschreibung).to_lowercase();
                    if !suche.split_whitespace().all(|w| text.contains(w)) {
                        continue;
                    }
                    let art = if f.ist_smd() { "SMD" } else { "THT" };
                    let aktiv = self.fp.wahl == f.name;
                    if ui
                        .selectable_label(aktiv, format!("{}  ·  {art}", f.name))
                        .on_hover_text(&f.beschreibung)
                        .clicked()
                    {
                        self.fp.wahl = f.name.clone();
                    }
                }
            });
    }

    /// Rechte Seite: Bild, Daten, Zuordnung.
    fn footprint_anzeige(&mut self, ui: &mut egui::Ui) {
        let Some(fp) = self
            .fp
            .liste
            .iter()
            .find(|f| f.name == self.fp.wahl)
            .cloned()
        else {
            return;
        };
        ui.heading(&fp.name);
        ui.weak(&fp.beschreibung);
        ui.horizontal(|ui| {
            let e = &mut self.fp.ebenen;
            ui.checkbox(&mut e.druck, "Bestückungsdruck");
            ui.checkbox(&mut e.umriss, "Körper");
            ui.checkbox(&mut e.courtyard, "Sperrfläche");
            ui.checkbox(&mut e.nummern, "Pad-Nummern");
        });
        footprint_bild(ui, &fp, egui::vec2(620.0, 320.0), self.fp.ebenen);
        ui.add_space(4.0);
        egui::Grid::new("fp_daten").num_columns(4).show(ui, |ui| {
            ui.strong("Pads");
            ui.label(fp.pad_nummern().len().to_string());
            ui.strong("Montage");
            ui.label(if fp.ist_smd() {
                "SMD (aufgelötet)"
            } else {
                "THT (durchgesteckt)"
            });
            ui.end_row();
            ui.strong("Bohrungen");
            let b: Vec<String> = fp
                .bohrungen()
                .iter()
                .map(|(d, n)| format!("{n} × Ø {} mm", mm(d.als_mm())))
                .collect();
            ui.label(if b.is_empty() {
                "keine".into()
            } else {
                b.join(", ")
            });
            ui.strong("Sperrfläche");
            let (a, c) = fp.courtyard;
            ui.label(format!(
                "{} × {} mm",
                mm((c.x - a.x).als_mm()),
                mm((c.y - a.y).als_mm())
            ));
            ui.end_row();
            ui.strong("Bauhöhe");
            ui.label(format!("{} mm", mm(fp.hoehe.als_mm())));
            ui.strong("Prüfung");
            let fehler = fp.pruefen();
            if fehler.is_empty() {
                ui.colored_label(egui::Color32::from_rgb(80, 180, 80), "in Ordnung");
            } else {
                let t: Vec<String> = fehler.iter().map(|f| f.to_string()).collect();
                ui.colored_label(ui.visuals().warn_fg_color, t.join("; "));
            }
            ui.end_row();
        });
        ui.separator();
        self.footprint_zuordnung(ui, &fp);
        ui.separator();
        ui.colored_label(
            ui.visuals().warn_fg_color,
            "⚠ Footprint immer mit dem Datenblatt vergleichen (Pinfolge, Bohrung, Maße).",
        );
    }

    /// Pin-Pad-Zuordnung zu einem Symbol als Tabelle.
    fn footprint_zuordnung(&mut self, ui: &mut egui::Ui, fp: &Footprint) {
        ui.horizontal(|ui| {
            ui.strong("Symbol-Zuordnung:");
            let namen: Vec<String> = self.projekt.symbole.keys().cloned().collect();
            let text = if self.fp.symbol.is_empty() {
                "(Symbol wählen)"
            } else {
                &self.fp.symbol
            };
            egui::ComboBox::from_id_salt("fp_symbol")
                .selected_text(text)
                .height(400.0)
                .show_ui(ui, |ui| {
                    for n in namen {
                        ui.selectable_value(&mut self.fp.symbol, n.clone(), n);
                    }
                });
        });
        let Some(symbol) = self.projekt.symbole.get(&self.fp.symbol) else {
            ui.weak("Wähle ein Symbol: dann siehst du, welcher Pin auf welchem Pad liegt.");
            return;
        };
        // Zuordnung aus der Datenbank, wenn es ein passendes Bauteil gibt
        let aus_db = self.db.as_ref().and_then(|db| {
            db.mit_footprint()
                .ok()?
                .into_iter()
                .find(|e| e.footprint == fp.name && e.symbol == symbol.name)
        });
        let (belegung, herkunft) = match &aus_db {
            Some(e) => (
                e.pinbelegung.clone(),
                format!("aus Bauteil „{}“", e.bezeichnung),
            ),
            None => (
                pinbelegung::vorschlag(symbol, fp),
                "Vorschlag (automatisch)".into(),
            ),
        };
        let p = pinbelegung::pruefen(symbol, fp, &belegung);
        ui.weak(herkunft);
        egui::Grid::new("fp_pins")
            .striped(true)
            .num_columns(3)
            .show(ui, |ui| {
                ui.strong("Pin (Symbol)");
                ui.strong("auf");
                ui.strong("Pad (Footprint)");
                ui.end_row();
                for (pin, pad) in &p.paare {
                    let name = symbol
                        .pins
                        .iter()
                        .find(|x| &x.nummer == pin)
                        .map(|x| x.name.as_str())
                        .unwrap_or("");
                    if name.is_empty() {
                        ui.monospace(pin);
                    } else {
                        ui.monospace(format!("{pin} ({name})"));
                    }
                    ui.label("->");
                    ui.monospace(pad);
                    ui.end_row();
                }
            });
        if p.ist_ok() && p.frei.is_empty() {
            ui.colored_label(
                egui::Color32::from_rgb(80, 180, 80),
                "✔ Alle Pins haben ein Pad.",
            );
        }
        for m in p.meldungen() {
            ui.colored_label(ui.visuals().warn_fg_color, m);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zahlen_natuerlich_sortieren() {
        let mut n = vec!["DIP-16", "DIP-8", "DIP-14", "Diode"];
        n.sort_by_key(|x| natuerlich(x));
        assert_eq!(n, vec!["Diode", "DIP-8", "DIP-14", "DIP-16"]);
        assert_eq!(mm(0.8), "0,8");
        assert_eq!(mm(2.54), "2,54");
        assert_eq!(mm(3.0), "3");
    }
}
