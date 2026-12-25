//! Leiste „Meldungen“ unten: Kurzschlüsse, Haus-Prüfung, Netze, Potenziale.

use eframe::egui;

use modul_haus::pruefregeln::Schwere;

use crate::zeilen::finger;

/// Eine Zeile. Der Text entsteht erst, wenn die Zeile gezeichnet wird.
enum Zeile<'a> {
    Verbund(&'a ecad_core::verbund::VerbundBefund),
    Ueberlappung(&'a (ecad_core::Punkt, ecad_core::Punkt)),
    Haus(&'a modul_haus::pruefregeln::HausBefund),
    Netz(&'a ecad_core::Netz),
    Text(String),
}

impl Zeile<'_> {
    fn finger(&self) -> u64 {
        match self {
            Zeile::Verbund(k) => finger((0, k.blatt, &k.text)),
            Zeile::Ueberlappung(s) => finger((1, s)),
            Zeile::Haus(b) => finger((2, b.blatt, b.schwere as u8, &b.text)),
            Zeile::Netz(n) => finger((3, &n.name, &n.anschluesse)),
            Zeile::Text(t) => finger((4, t)),
        }
    }

    fn zeigen(&self, ui: &mut egui::Ui) -> egui::Response {
        let (rot, gelb) = (ui.visuals().error_fg_color, ui.visuals().warn_fg_color);
        match self {
            Zeile::Verbund(k) => {
                let ort = k.blatt.map(|n| format!("Blatt {n}: ")).unwrap_or_default();
                let farbe = if k.kurzschluss { rot } else { gelb };
                ui.colored_label(farbe, format!("{ort}{}", k.text))
            }
            Zeile::Ueberlappung((a, b)) => {
                let text = format!(
                    "Achtung: Leitungen liegen übereinander von X {} Y {} bis X {} Y {} mm (rot markiert). Bitte prüfen!",
                    a.x.als_mm(),
                    a.y.als_mm(),
                    b.x.als_mm(),
                    b.y.als_mm()
                );
                ui.colored_label(gelb, text.replace('.', ","))
            }
            Zeile::Haus(b) => {
                let (farbe, wort) = match b.schwere {
                    Schwere::Fehler => (rot, "Fehler"),
                    Schwere::Warnung => (gelb, "Warnung"),
                    Schwere::Hinweis => (ui.visuals().weak_text_color(), "Hinweis"),
                };
                let ort = b.blatt.map(|n| format!(" Blatt {n}")).unwrap_or_default();
                ui.colored_label(farbe, format!("{wort}{ort}: {}", b.text))
            }
            Zeile::Netz(n) => ui.monospace(n.als_zeile()),
            Zeile::Text(t) => ui.monospace(t),
        }
    }
}

impl super::ElektroCadApp {
    pub(crate) fn meldungen(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.strong("Meldungen");
            ui.label(format!(
                "{} Netze, {} offene Pins",
                self.netze.netze.len(),
                self.netze.offene_pins.len()
            ));
            if !self.haus_befunde.is_empty() {
                ui.separator();
                ui.label(format!("Haus-Prüfung: {} Befunde", self.haus_befunde.len()));
            }
        });
        // Kurzschluss zuerst und rot: sicherheitsrelevant!
        // (ganzes Projekt, auch über Klemmen und andere Blätter)
        let mut zeilen: Vec<Zeile> = self.verbund_befunde.iter().map(Zeile::Verbund).collect();
        // Leitungen übereinander: man sieht nur eine – gefährlich
        zeilen.extend(self.ueberlappungen.iter().map(Zeile::Ueberlappung));
        // Haus-Prüfung: Fehler rot, Warnung gelb, Hinweis grau
        zeilen.extend(self.haus_befunde.iter().map(Zeile::Haus));
        zeilen.extend(self.netze.netze.iter().map(Zeile::Netz));
        zeilen.extend(self.netze.offene_zeile().map(Zeile::Text));
        // Potenziale im Projekt: auf welchen Blättern?
        let uebersicht: Vec<String> = self
            .potenzial_blaetter
            .iter()
            .map(|(name, nr)| {
                let liste: Vec<String> = nr.iter().map(|n| n.to_string()).collect();
                format!("{name} (Blatt {})", liste.join(", "))
            })
            .collect();
        if !uebersicht.is_empty() {
            let text = format!("Potenziale: {}", uebersicht.join("  "));
            zeilen.push(Zeile::Text(text));
        }
        egui::ScrollArea::vertical()
            .max_height(130.0)
            .show(ui, |ui| {
                self.zeilen[0].zeigen(
                    ui,
                    zeilen.len(),
                    |i| zeilen[i].finger(),
                    |ui, i| zeilen[i].zeigen(ui),
                );
            });
    }
}
