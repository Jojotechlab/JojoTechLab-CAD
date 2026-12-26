//! Obere Leiste: Modul-Reiter und Werkzeuge.
//!
//! Beide Zeilen brechen um ("horizontal_wrapped"): Bei schmalem Fenster
//! rutschen Knöpfe in die nächste Zeile statt aus dem Bild.
//! Die Fenster (Bauteile, Stückliste, …) liegen gesammelt im Menü "Fenster".

use super::*;

/// Welche Bilder-Leiste der Reiter Haus zeigt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HausLeiste {
    Grundriss,
    Stromlaufplan,
    Bastel,
}

impl HausLeiste {
    const ALLE: [HausLeiste; 3] = [
        HausLeiste::Grundriss,
        HausLeiste::Stromlaufplan,
        HausLeiste::Bastel,
    ];

    /// Am Anfang "Grundriss". Für Screenshots: ELEKTROCAD_HAUS=Stromlaufplan
    pub(crate) fn neu() -> HausLeiste {
        let wunsch = std::env::var("ELEKTROCAD_HAUS").unwrap_or_default();
        let gefunden = Self::ALLE.into_iter().find(|l| l.text().0 == wunsch);
        gefunden.unwrap_or(HausLeiste::Grundriss)
    }

    /// (Name, Tipp)
    fn text(self) -> (&'static str, &'static str) {
        match self {
            HausLeiste::Grundriss => ("Grundriss", "Wo sitzt was? Ein Strich je Leitung"),
            HausLeiste::Stromlaufplan => (
                "Stromlaufplan",
                "Wie ist es verdrahtet? L, N und PE einzeln.\n\
                 Gleiches Kennzeichen wie im Grundriss = gleiches Gerät",
            ),
            HausLeiste::Bastel => ("Bastel", "Kleinspannung, Elektronik"),
        }
    }

    fn symbole(self) -> &'static [(&'static str, &'static str)] {
        match self {
            HausLeiste::Grundriss => &modul_haus::PALETTE,
            HausLeiste::Stromlaufplan => &modul_haus::STROMLAUFPLAN,
            HausLeiste::Bastel => &modul_haus::bastel::BASTEL,
        }
    }
}

/// Menü "Fenster", in Gruppen: (Funktion, Text, Tipp).
const FENSTER: [&[(Funktion, &str, &str)]; 5] = [
    &[
        (
            Funktion::Bauteile,
            "Bauteile …",
            "Bauteil-Datenbank: suchen und setzen",
        ),
        (
            Funktion::Kataloge,
            "Hersteller-Kataloge …",
            "Kataloge importieren: BMEcat, CSV",
        ),
        (
            Funktion::SymbolEditor,
            "Symbol-Editor …",
            "Eigene Symbole zeichnen oder vorhandene ändern",
        ),
        (
            Funktion::Stueckliste,
            "Stückliste …",
            "Alle Bauteile des Projekts, CSV für Excel",
        ),
        (
            Funktion::Bausteine,
            "Bausteine …",
            "Fertige Grundschaltungen einsetzen, eigene speichern",
        ),
        (
            Funktion::Simulation,
            "Simulation …",
            "Plan durchklicken: Taster drücken, Schütze ziehen an",
        ),
    ],
    &[(
        Funktion::Verknuepfung,
        "Grundriss und Stromlaufplan …",
        "Welches Gerät steht in beiden Plänen, was fehlt noch?",
    )],
    &[
        (
            Funktion::Betriebsmittel,
            "Betriebsmittel …",
            "Kennzeichen (BMK) nach IEC 81346: Übersicht, nummerieren",
        ),
        (
            Funktion::Klemmenplan,
            "Klemmenplan …",
            "Alle Klemmenleisten: innen/außen, Brücken, CSV",
        ),
        (
            Funktion::Kabel,
            "Kabel …",
            "Kabel mit Aderliste (Adern automatisch)",
        ),
        (
            Funktion::Leitungen,
            "Leitungen …",
            "Verbindungsnummern, Farben, Verdrahtungsliste",
        ),
        (
            Funktion::Querverweise,
            "Querverweise …",
            "Alle Querverweise: automatisch, von Hand, weicht ab",
        ),
        (
            Funktion::Aufbau,
            "Schrank-Aufbau …",
            "Montageplatte mit Hutschienen und Kanälen, Geräte maßstäblich",
        ),
        (
            Funktion::Sps,
            "SPS E/A-Liste …",
            "Ein- und Ausgänge mit Adresse und angeschlossenem Gerät",
        ),
        (
            Funktion::Etiketten,
            "Etiketten …",
            "Schilder für Geräte, Klemmen, Kabel und Leitungen",
        ),
    ],
    &[
        (
            Funktion::Footprints,
            "Footprints …",
            "Footprints ansehen: Pads, Bohrungen, Pin-Pad-Zuordnung",
        ),
        (
            Funktion::Platine,
            "Platine …",
            "Schaltplan übernehmen, Platine mit Luftlinien",
        ),
    ],
    &[
        (
            Funktion::Pruefen,
            "Prüfen & Berichte …",
            "Alle Prüfregeln, Inhaltsverzeichnis, Gesamtbericht",
        ),
        (
            Funktion::Vergleich,
            "Pläne vergleichen …",
            "Was ist seit einem älteren Stand anders?",
        ),
        (
            Funktion::KicadImport,
            "KiCad-Import …",
            "KiCad-Symbole in die Bibliothek holen",
        ),
    ],
];

impl ElektroCadApp {
    pub(crate) fn reiter_und_werkzeuge(&mut self, ui: &mut egui::Ui) {
        self.reiter_zeile(ui);
        // Zeile 1: Datei, Modul-Reiter, Fenster-Menü, Rückgängig, Ansicht
        ui.horizontal_wrapped(|ui| {
            self.datei_menue(ui);
            self.formblatt_menue(ui);
            ui.heading("JojoTechLab CAD");
            ui.separator();
            for modul in Modul::ALLE
                .into_iter()
                .filter(|m| m.an(&self.programm.module))
            {
                ui.selectable_value(
                    &mut self.modul,
                    modul,
                    egui::RichText::new(modul.name()).size(16.0),
                );
            }
            ui.separator();
            self.fenster_menue(ui);
            self.rueckgaengig_knoepfe(ui);
            ui.separator();
            self.ansicht_menue(ui);
            ui.toggle_value(&mut self.eigenschaften_offen, "Eigenschaften");
            ui.toggle_value(&mut self.programm_fenster.offen, "⚙ Einstellungen")
                .on_hover_text("Module, Stufe (Einsteiger, Fortgeschritten, Profi), Farben");
            if ui
                .button("🔍")
                .on_hover_text("Suchen & Ersetzen (Strg+F)")
                .clicked()
            {
                self.mehr.suchen.offen = true;
            }
            if ui
                .button("❓")
                .on_hover_text("Tastenübersicht (F1)")
                .clicked()
            {
                self.mehr.hilfe_offen = !self.mehr.hilfe_offen;
            }
        });
        // Zeile 2: Werkzeuge und Symbol-Palette des Moduls
        ui.horizontal_wrapped(|ui| {
            if self.fb.an {
                self.fb_werkzeugzeile(ui);
                return;
            }
            for w in GRUND_WERKZEUGE.iter().chain(self.modul.werkzeuge()) {
                if Funktion::von_werkzeug(w).is_some_and(|f| !self.zeigt(f)) {
                    continue;
                }
                if ui.selectable_value(&mut self.werkzeug, *w, *w).clicked() {
                    self.leitung_punkte.clear();
                }
            }
            // "Schütz" und "Klemme" setzen das passende Symbol
            match self.werkzeug {
                "Schütz" => self.symbol_waehlen("spule"),
                "Klemme" => self.symbol_waehlen("klemme"),
                _ => {}
            }
            // "Stromkreis", "Kabel", "Footprint" … sind keine Zeichen-Werkzeuge:
            // sie öffnen ihr Fenster
            if let Some(f) = Funktion::von_werkzeug(self.werkzeug) {
                self.fenster_oeffnen(f);
                self.platine_werkzeug_waehlen(self.werkzeug);
                self.werkzeug = "Auswahl";
            }
            if matches!(self.modul, Modul::Haus | Modul::Schaltschrank) {
                ui.separator();
                self.symbol_palette(ui);
            }
            if self.werkzeug == "Symbol" {
                ui.separator();
                self.symbol_liste(ui);
            }
        });
    }

    /// Menü "Fenster": alle Zusatz-Fenster an einer Stelle (spart Platz).
    /// Zeigt nur, was zur Stufe und zum gewählten Modul passt.
    fn fenster_menue(&mut self, ui: &mut egui::Ui) {
        let gruppen: Vec<Vec<_>> = FENSTER
            .iter()
            .map(|g| {
                g.iter()
                    .filter(|(f, _, _)| self.zeigt(*f) && f.modul().is_none_or(|m| m == self.modul))
                    .collect()
            })
            .filter(|g: &Vec<_>| !g.is_empty())
            .collect();
        // Einsteiger: kein leeres Menü zeigen
        if gruppen.is_empty() {
            return;
        }
        ui.menu_button("Fenster ⏷", |ui| {
            for (i, gruppe) in gruppen.iter().enumerate() {
                if i > 0 {
                    ui.separator();
                }
                for (f, text, tipp) in gruppe {
                    if ui.button(*text).on_hover_text(*tipp).clicked() {
                        self.fenster_oeffnen(*f);
                        ui.close();
                    }
                }
            }
        })
        .response
        .on_hover_text("Zusatz-Fenster zu diesem Modul");
        ui.separator();
    }

    fn rueckgaengig_knoepfe(&mut self, ui: &mut egui::Ui) {
        if ui
            .add_enabled(self.verlauf.kann_zurueck(), egui::Button::new("Rückgängig"))
            .on_hover_text("Strg+Z")
            .clicked()
        {
            self.rueckgaengig(false);
        }
        self.schritte_menue(ui);
        if ui
            .add_enabled(self.verlauf.kann_vor(), egui::Button::new("Wiederholen"))
            .on_hover_text("Strg+Y")
            .clicked()
        {
            self.rueckgaengig(true);
        }
    }

    /// Umschalter (Grundriss … bzw. Steuerung/Hauptstrom) + Symbolbilder.
    fn symbol_palette(&mut self, ui: &mut egui::Ui) {
        let leiste: &[(&str, &str)] = if self.modul == Modul::Haus {
            for l in HausLeiste::ALLE {
                let (name, tipp) = l.text();
                ui.selectable_value(&mut self.haus_leiste, l, name)
                    .on_hover_text(tipp);
            }
            self.haus_leiste.symbole()
        } else {
            ui.selectable_value(&mut self.hauptstrom_leiste, false, "Steuerung");
            ui.selectable_value(&mut self.hauptstrom_leiste, true, "Hauptstrom");
            if self.hauptstrom_leiste {
                &modul_schrank::HAUPTSTROM
            } else {
                &modul_schrank::STEUERUNG
            }
        };
        for &(name, anzeige) in leiste {
            let aktiv = self.werkzeug == "Symbol" && self.symbol_wahl == name;
            // Noch nicht im Projekt: Bild des eingebauten Symbols (kommt beim Klick dazu)
            let symbol = self
                .projekt
                .symbole
                .get(name)
                .or_else(|| vorschau::eingebaut(name));
            let bild = vorschau::symbol_vorschau(ui, symbol, 26.0).on_hover_text(anzeige);
            if aktiv {
                ui.painter().rect_stroke(
                    bild.rect.expand(1.5),
                    3.0,
                    Stroke::new(2.0_f32, ui.visuals().selection.bg_fill),
                    StrokeKind::Outside,
                );
            }
            // Rechtsklick auf das Bild: Symbol bearbeiten
            if self.zeigt(Funktion::SymbolEditor) {
                bild.context_menu(|ui| {
                    if ui.button("Symbol bearbeiten …").clicked() {
                        self.symbol_bearbeiten(name);
                        ui.close();
                    }
                });
            }
            if bild.clicked() {
                self.symbol_waehlen(name);
            }
        }
    }

    /// Symbol für das Werkzeug "Symbol" wählen (aus Leiste oben oder links).
    pub(crate) fn symbol_waehlen(&mut self, name: &str) {
        // Symbole gehören in den Plan, nicht ins Formblatt
        if self.fb.an {
            self.fb_schalten(false);
        }
        // Symbol fehlt (z. B. alte Datei)? Dann holen.
        if self.meine.liste.contains_key(name) {
            if !self.meine_ins_projekt(name) {
                return;
            }
        } else if !self.projekt.symbole.contains_key(name) {
            self.verlauf.merken(&self.projekt);
            modul_haus::symbole_hinzufuegen(&mut self.projekt);
            modul_schrank::symbole_hinzufuegen(&mut self.projekt);
            self.geaendert = true;
        }
        self.symbol_wahl = name.to_string();
        self.werkzeug = "Symbol";
        self.artikel_wahl = None;
        self.gegenstueck_vergessen();
        self.leitung_punkte.clear();
    }

    /// Auswahlliste aller Symbole (nur beim Werkzeug "Symbol").
    fn symbol_liste(&mut self, ui: &mut egui::Ui) {
        let namen: Vec<String> = self.projekt.symbole.keys().cloned().collect();
        // Bild des gewählten Symbols direkt neben der Liste
        vorschau::symbol_vorschau(ui, self.projekt.symbole.get(&self.symbol_wahl), 22.0);
        egui::ComboBox::from_id_salt("symbol_wahl")
            .selected_text(&self.symbol_wahl)
            .height(500.0)
            .show_ui(ui, |ui| {
                for n in namen {
                    ui.horizontal(|ui| {
                        let bild =
                            vorschau::symbol_vorschau(ui, self.projekt.symbole.get(&n), 36.0);
                        if bild.clicked() {
                            self.symbol_wahl = n.clone();
                        }
                        ui.selectable_value(&mut self.symbol_wahl, n.clone(), &n);
                    });
                }
            });
    }
}
