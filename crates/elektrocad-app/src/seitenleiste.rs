//! Linke Leiste (Variante C, wie KiCad): schmale Icon-Spalte, Klick öffnet den Bereich.
//! Bereiche: Projekt (Blätter), Symbole, Blatt (Einstellungen), Klemmen.

use super::*;

/// Bereich der linken Leiste.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Bereich {
    Projekt,
    Symbole,
    Blatt,
    Klemmen,
}

impl Bereich {
    pub(crate) const ALLE: [Bereich; 4] = [
        Bereich::Projekt,
        Bereich::Symbole,
        Bereich::Blatt,
        Bereich::Klemmen,
    ];

    /// Icon in der schmalen Spalte.
    pub(crate) fn icon(self) -> &'static str {
        match self {
            Bereich::Projekt => "📁",
            Bereich::Symbole => "⚡",
            Bereich::Blatt => "📄",
            Bereich::Klemmen => "🔌",
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Bereich::Projekt => "Projekt (Blätter)",
            Bereich::Symbole => "Symbole",
            Bereich::Blatt => "Blatt einstellen",
            Bereich::Klemmen => "Klemmenleisten",
        }
    }
}

/// Gruppe mit den eigenen Symbolen aus der Datenbank.
const MEINE: &str = "Meine Symbole (alle Projekte)";

/// Symbole einer Gruppe: (Name, Anzeigename).
type Symbole = &'static [(&'static str, &'static str)];

/// Gruppen der Symbol-Liste: (Modul, Titel, Symbole).
fn symbol_gruppen() -> [(Modul, &'static str, Symbole); 5] {
    [
        (Modul::Schaltschrank, "Steuerung", &modul_schrank::STEUERUNG),
        (
            Modul::Schaltschrank,
            "Hauptstrom",
            &modul_schrank::HAUPTSTROM,
        ),
        (Modul::Haus, "Haus: Grundriss", &modul_haus::PALETTE),
        (
            Modul::Haus,
            "Haus: Stromlaufplan",
            &modul_haus::STROMLAUFPLAN,
        ),
        (Modul::Haus, "Bastel", &modul_haus::bastel::BASTEL),
    ]
}

/// Deutscher Name eines eingebauten Symbols, sonst der Name selbst.
pub(crate) fn anzeigename(name: &str) -> &str {
    let mut alle = symbol_gruppen().into_iter().flat_map(|(_, _, g)| g);
    alle.find(|(n, _)| *n == name)
        .map_or(name, |(_, anzeige)| *anzeige)
}

/// Passt das Symbol zum Suchtext? (Name oder Anzeigename, ohne Groß/klein)
pub(crate) fn passt(suche: &str, name: &str, anzeige: &str) -> bool {
    let s = suche.trim().to_lowercase();
    s.is_empty() || name.to_lowercase().contains(&s) || anzeige.to_lowercase().contains(&s)
}

impl ElektroCadApp {
    /// Icon-Spalte: Klick wählt den Bereich, nochmal Klick klappt ihn zu.
    pub(crate) fn icon_spalte(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(4.0);
            for b in Bereich::ALLE {
                if b == Bereich::Klemmen && !self.zeigt(Funktion::Klemmenleisten) {
                    continue;
                }
                let aktiv = self.bereich == Some(b);
                let knopf =
                    egui::Button::selectable(aktiv, egui::RichText::new(b.icon()).size(20.0))
                        .min_size(Vec2::splat(34.0));
                if ui.add(knopf).on_hover_text(b.name()).clicked() {
                    self.bereich = if aktiv { None } else { Some(b) };
                }
                ui.add_space(2.0);
            }
        });
    }

    /// Inhalt des gewählten Bereichs.
    pub(crate) fn bereich_inhalt(&mut self, ui: &mut egui::Ui) {
        match self.bereich {
            Some(Bereich::Projekt) => {
                egui::ScrollArea::vertical().show(ui, |ui| self.projektbaum(ui));
            }
            Some(Bereich::Symbole) => self.symbol_bereich(ui),
            Some(Bereich::Blatt) => self.blatt_einstellungen(ui),
            Some(Bereich::Klemmen) => {
                egui::ScrollArea::vertical().show(ui, |ui| self.klemmen_baum(ui));
            }
            None => {}
        }
    }

    /// Symbolgruppen ausgeschalteter Module ausblenden. Ist nur "Platine" an,
    /// bleiben alle da: ein Schaltplan braucht Symbole.
    fn gruppe_sichtbar(&self, m: Modul) -> bool {
        let an = &self.programm.module;
        m.an(an) || !(an.haus || an.schrank)
    }

    /// Symbole: Suche + aufklappbare Gruppen mit Bildern.
    /// Klick = setzen, Rechtsklick = bearbeiten.
    fn symbol_bereich(&mut self, ui: &mut egui::Ui) {
        ui.heading("⚡ Symbole");
        ui.add(
            egui::TextEdit::singleline(&mut self.symbol_suche)
                .hint_text("🔍 suchen …")
                .desired_width(f32::INFINITY),
        );
        if ui
            .button("Symbole im Plan erneuern …")
            .on_hover_text("Alter Plan? Hier bekommt er die aktuellen Zeichnungen")
            .clicked()
        {
            self.erneuern_oeffnen();
        }
        self.meine_symbole_laden();
        let bearbeitbar = self.zeigt(Funktion::SymbolEditor);
        ui.weak(if bearbeitbar {
            "Klick = setzen, Rechtsklick = bearbeiten"
        } else {
            "Klick = setzen"
        });
        let suche = self.symbol_suche.clone();
        // Eigene Symbole: im Projekt, aber in keiner Gruppe
        let in_gruppe = |n: &str| {
            symbol_gruppen()
                .iter()
                .any(|(_, _, g)| g.iter().any(|(x, _)| *x == n))
        };
        let eigene: Vec<(String, String)> = self
            .projekt
            .symbole
            .keys()
            .filter(|n| !in_gruppe(n) && !self.meine.liste.contains_key(*n))
            .map(|n| (n.clone(), n.clone()))
            .collect();
        let mut gruppen: Vec<(&str, Vec<(String, String)>)> = symbol_gruppen()
            .iter()
            .filter(|(m, _, _)| self.gruppe_sichtbar(*m))
            .map(|(_, t, g)| {
                let liste = g
                    .iter()
                    .map(|(n, a)| (n.to_string(), a.to_string()))
                    .collect();
                (*t, liste)
            })
            .collect();
        let meine = self.meine.liste.keys().map(|n| (n.clone(), n.clone()));
        gruppen.push((MEINE, meine.collect()));
        gruppen.push(("Weitere in diesem Projekt", eigene));
        // Oberste Gruppe ist am Anfang aufgeklappt
        let erste = gruppen[0].0;
        let mut gewaehlt: Option<String> = None;
        let mut bearbeiten: Option<String> = None;
        let mut merken: Option<String> = None;
        let mut loeschen: Option<String> = None;
        if let Some(m) = &self.meine.meldung {
            ui.weak(m);
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (titel, liste) in gruppen {
                let treffer: Vec<_> = liste.iter().filter(|(n, a)| passt(&suche, n, a)).collect();
                if treffer.is_empty() {
                    continue;
                }
                egui::CollapsingHeader::new(format!("{titel} ({})", treffer.len()))
                    .id_salt(titel)
                    .default_open(!suche.trim().is_empty() || titel == erste || titel == MEINE)
                    .open((!suche.trim().is_empty()).then_some(true))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for (name, anzeige) in treffer {
                                let aktiv = self.werkzeug == "Symbol" && self.symbol_wahl == *name;
                                let bild = vorschau::symbol_vorschau(
                                    ui,
                                    self.projekt
                                        .symbole
                                        .get(name)
                                        .or_else(|| self.meine.liste.get(name))
                                        .or_else(|| vorschau::eingebaut(name)),
                                    34.0,
                                )
                                .on_hover_text(anzeige);
                                if aktiv {
                                    ui.painter().rect_stroke(
                                        bild.rect.expand(1.5),
                                        3.0,
                                        Stroke::new(2.0_f32, ui.visuals().selection.bg_fill),
                                        StrokeKind::Outside,
                                    );
                                }
                                if bild.clicked() {
                                    gewaehlt = Some(name.clone());
                                }
                                if bearbeitbar {
                                    bild.context_menu(|ui| {
                                        if ui.button("Symbol bearbeiten …").clicked() {
                                            bearbeiten = Some(name.clone());
                                            ui.close();
                                        }
                                        if titel == MEINE {
                                            ui.menu_button(
                                                "Aus „Meine Symbole“ löschen",
                                                |ui| {
                                                    if ui.button("Ja, löschen").clicked() {
                                                        loeschen = Some(name.clone());
                                                        ui.close();
                                                    }
                                                },
                                            );
                                        } else if vorschau::eingebaut(name).is_none()
                                            && ui.button("In „Meine Symbole“ speichern").clicked()
                                        {
                                            merken = Some(name.clone());
                                            ui.close();
                                        }
                                    });
                                }
                            }
                        });
                    });
            }
        });
        if let Some(n) = gewaehlt {
            self.symbol_waehlen(&n);
        }
        if let Some(n) = bearbeiten {
            self.symbol_bearbeiten(&n);
        }
        if let Some(s) = merken.and_then(|n| self.projekt.symbole.get(&n).cloned()) {
            self.meine.meldung = Some(self.meine_symbole_speichern(&s));
        }
        if let Some(n) = loeschen {
            self.meine_symbole_loeschen(&n);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suche_findet_name_und_anzeige() {
        assert!(passt("", "schliesser", "Schließer"));
        assert!(passt("SCHLIE", "schliesser", "Schließer"));
        assert!(passt("ließ", "schliesser", "Schließer"));
        assert!(!passt("motor", "schliesser", "Schließer"));
    }

    #[test]
    fn bereich_auf_und_zu() {
        let mut app = ElektroCadApp::neu();
        assert_eq!(app.bereich, Some(Bereich::Projekt));
        // Gruppen enthalten nur Symbole, die es auch gibt
        for (_, _, g) in symbol_gruppen() {
            for (n, _) in g {
                assert!(app.projekt.symbole.contains_key(*n), "{n} fehlt");
            }
        }
        app.bereich = None;
        assert!(app.bereich.is_none());
    }
}
