//! Symbol-Editor-Fenster in der App (ausgelagert aus symbol_fenster.rs, unverändert).

use super::*;

/// Eintrag bei "Art" für einpolige Symbole.
const GRUNDRISS: &str = "Grundriss";

/// Freier Name für eine Kopie: "motor" -> "motor_2".
fn kopie_name(name: &str, belegt: impl Fn(&str) -> bool) -> String {
    let stamm = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let stamm = stamm.strip_suffix('_').unwrap_or(name);
    let mut n = 2;
    while belegt(&format!("{stamm}_{n}")) {
        n += 1;
    }
    format!("{stamm}_{n}")
}

impl crate::ElektroCadApp {
    /// Fenster des Symbol-Editors.
    pub(crate) fn symbol_editor_fenster(&mut self, ctx: &egui::Context) {
        if !self.sym.offen {
            return;
        }
        self.sym.tasten(ctx);
        self.meine_symbole_laden();
        let mut offen = true;
        let mut ins_projekt = false;
        let mut in_db = false;
        let mut bib_aktion = None;
        let fenster = egui::Window::new("Symbol-Editor")
            .open(&mut offen)
            .default_width(820.0)
            .show(ctx, |ui| {
                let e = &mut self.sym;
                ui.horizontal(|ui| {
                    if ui.button("Neu").clicked() {
                        e.laden(se::leer("mein_symbol", "X"));
                    }
                    ui.menu_button("Vorlage ⏷", |ui| {
                        for (name, text) in ecad_editor::symbol_vorlagen::VORLAGEN {
                            if ui.button(text).clicked() {
                                if let Some(s) = ecad_editor::symbol_vorlagen::vorlage(name) {
                                    e.laden(s);
                                }
                                ui.close();
                            }
                        }
                    });
                    if ui
                        .button("Kopie")
                        .on_hover_text("Unter neuem Namen weiter: Das Original bleibt, wie es ist")
                        .clicked()
                    {
                        e.symbol.name = kopie_name(&e.symbol.name, |n| {
                            self.projekt.symbole.contains_key(n) || self.meine.liste.contains_key(n)
                        });
                        e.meldung = Some("Kopie: Das Original bleibt unverändert.".into());
                    }
                    egui::ComboBox::from_id_salt("sym_oeffnen")
                        .selected_text("Öffnen …")
                        .height(400.0)
                        .show_ui(ui, |ui| {
                            for (name, s) in &self.projekt.symbole {
                                ui.horizontal(|ui| {
                                    let bild = crate::vorschau::symbol_vorschau(ui, Some(s), 28.0);
                                    if bild.clicked() || ui.selectable_label(false, name).clicked()
                                    {
                                        e.laden(s.clone());
                                    }
                                });
                            }
                        });
                    bib_aktion = e.bibliothek_menue(ui);
                    ui.separator();
                    ui.label("Name");
                    ui.add(egui::TextEdit::singleline(&mut e.symbol.name).desired_width(140.0));
                    ui.label("Kennbuchstabe");
                    ui.add(
                        egui::TextEdit::singleline(&mut e.symbol.kennbuchstabe).desired_width(32.0),
                    );
                    ui.label("Art");
                    let s = &mut e.symbol;
                    egui::ComboBox::from_id_salt("sym_art")
                        .selected_text(if s.einpolig {
                            GRUNDRISS
                        } else {
                            art_name(s.art)
                        })
                        .show_ui(ui, |ui| {
                            for a in [
                                SymbolArt::Allgemein,
                                SymbolArt::Spule,
                                SymbolArt::Schliesser,
                                SymbolArt::Oeffner,
                                SymbolArt::Klemme,
                                SymbolArt::Unterbrechung,
                            ] {
                                let aktiv = !s.einpolig && s.art == a;
                                if ui.selectable_label(aktiv, art_name(a)).clicked() {
                                    (s.art, s.einpolig) = (a, false);
                                }
                            }
                            if ui
                                .selectable_label(s.einpolig, GRUNDRISS)
                                .on_hover_text(
                                    "Hausinstallation: Ein Anschluss ist die ganze Leitung.\n\
                                     Gleiches Kennzeichen im Stromlaufplan = gleiches Gerät",
                                )
                                .clicked()
                            {
                                (s.art, s.einpolig) = (SymbolArt::Allgemein, true);
                            }
                        });
                });
                ui.horizontal(|ui| {
                    for w in SWerkzeug::ALLE {
                        if ui
                            .selectable_value(&mut e.werkzeug, w, w.name())
                            .on_hover_text(format!("Taste {}", w.taste().name()))
                            .clicked()
                        {
                            e.punkte.clear();
                        }
                    }
                    if matches!(
                        e.werkzeug,
                        SWerkzeug::Linie | SWerkzeug::Rechteck | SWerkzeug::Kreis
                    ) {
                        ui.checkbox(&mut e.gefuellt, "gefüllt");
                    }
                    if e.werkzeug == SWerkzeug::Text {
                        ui.add(egui::TextEdit::singleline(&mut e.text).desired_width(80.0));
                    }
                    ui.separator();
                    if ui
                        .add_enabled(e.verlauf.kann_zurueck(), egui::Button::new("Rückgängig"))
                        .clicked()
                    {
                        e.zurueck(false);
                    }
                    if ui
                        .add_enabled(e.verlauf.kann_vor(), egui::Button::new("Wiederholen"))
                        .clicked()
                    {
                        e.zurueck(true);
                    }
                    if ui
                        .add_enabled(!e.auswahl.is_empty(), egui::Button::new("Löschen (Entf)"))
                        .clicked()
                    {
                        e.auswahl_loeschen();
                    }
                });
                e.leiste_bearbeiten(ui, ctx);
                ui.horizontal(|ui| {
                    ui.toggle_value(&mut e.hilfe_offen, "⌨ Tasten")
                        .on_hover_text("F1: alle Tastenkürzel");
                    ui.weak(e.werkzeug.hilfe());
                });
                if e.hilfe_offen {
                    egui::Grid::new("sym_kuerzel")
                        .num_columns(4)
                        .spacing([16.0, 2.0])
                        .show(ui, |ui| {
                            for (i, (taste, was)) in KUERZEL.iter().enumerate() {
                                ui.monospace(*taste);
                                ui.label(*was);
                                if i % 2 == 1 {
                                    ui.end_row();
                                }
                            }
                        });
                }
                ui.horizontal_top(|ui| {
                    e.flaeche(ui);
                    ui.vertical(|ui| {
                        ui.strong("Anschlüsse (Pins)");
                        let mut weg = None;
                        // Für Rückgängig: Stand vor Haken/Auswahl-Änderungen
                        let vorher = e.symbol.clone();
                        let mut umgestellt = false;
                        let mut getippt = None;
                        egui::Grid::new("sym_pins").num_columns(7).show(ui, |ui| {
                            ui.weak("Nr").on_hover_text("Anschlussnummer, z. B. 13, A1");
                            ui.weak("#").on_hover_text("Nummer auf dem Blatt zeigen");
                            ui.weak("Name");
                            ui.weak("N").on_hover_text("Name auf dem Blatt zeigen");
                            ui.weak("Art")
                                .on_hover_text("Elektrische Art (für spätere Prüfungen)");
                            ui.weak("Ort (mm)");
                            ui.label("");
                            ui.end_row();
                            for (i, p) in e.symbol.pins.iter_mut().enumerate() {
                                let f = ui.add(
                                    egui::TextEdit::singleline(&mut p.nummer).desired_width(36.0),
                                );
                                if f.changed() {
                                    getippt = Some(f.id);
                                }
                                let mut zeigen = !p.nummer_aus;
                                if ui.checkbox(&mut zeigen, "").changed() {
                                    p.nummer_aus = !zeigen;
                                    umgestellt = true;
                                }
                                let f = ui.add(
                                    egui::TextEdit::singleline(&mut p.name).desired_width(60.0),
                                );
                                if f.changed() {
                                    getippt = Some(f.id);
                                }
                                umgestellt |= ui.checkbox(&mut p.name_zeigen, "").changed();
                                egui::ComboBox::from_id_salt(("pin_art", i))
                                    .width(78.0)
                                    .selected_text(p.art.name())
                                    .show_ui(ui, |ui| {
                                        for a in PinArt::ALLE {
                                            umgestellt |= ui
                                                .selectable_value(&mut p.art, a, a.name())
                                                .changed();
                                        }
                                    });
                                ui.weak(
                                    format!(
                                        "{} | {}",
                                        p.position.x.als_mm(),
                                        p.position.y.als_mm()
                                    )
                                    .replace('.', ","),
                                );
                                if ui.small_button("x").clicked() {
                                    weg = Some(i);
                                }
                                ui.end_row();
                            }
                        });
                        if let Some(feld) = getippt {
                            e.text_merken(feld, &vorher);
                        }
                        if umgestellt {
                            e.text_feld = None;
                            e.verlauf.merken(&vorher);
                        }
                        if !e.symbol.pins.is_empty() {
                            ui.horizontal(|ui| {
                                if ui.small_button("Alle Nummern zeigen").clicked() {
                                    e.aendern(|s| {
                                        s.pins.iter_mut().for_each(|p| p.nummer_aus = false)
                                    });
                                }
                                if ui.small_button("Alle aus").clicked() {
                                    e.aendern(|s| {
                                        s.pins.iter_mut().for_each(|p| p.nummer_aus = true)
                                    });
                                }
                            });
                        }
                        if let Some(i) = weg {
                            e.aendern(|s| se::element_loeschen(s, Element::Pin(i)));
                        }
                        if let Some(q) = &e.symbol.quelle {
                            ui.separator();
                            ui.weak(format!("Herkunft: {}", q.herkunft));
                            ui.weak(format!("Lizenz: {} (bleibt erhalten)", q.lizenz));
                        }
                    });
                });
                ui.separator();
                let probleme = se::pruefen(&e.symbol);
                for p in &probleme {
                    ui.colored_label(Color32::from_rgb(230, 160, 40), format!("• {p}"));
                }
                // Hinweise verhindern das Speichern nicht
                for h in se::hinweise(&e.symbol) {
                    ui.colored_label(Color32::from_rgb(120, 170, 230), format!("Hinweis: {h}"));
                }
                ui.horizontal(|ui| {
                    let ok = probleme.is_empty();
                    let schon = self.projekt.symbole.contains_key(&e.symbol.name);
                    let text = if schon {
                        "Im Projekt ersetzen"
                    } else {
                        "Ins Projekt übernehmen"
                    };
                    let in_meine = if self.meine.liste.contains_key(&e.symbol.name) {
                        "In „Meine Symbole“ ersetzen"
                    } else {
                        "In „Meine Symbole“ speichern"
                    };
                    ins_projekt = ui.add_enabled(ok, egui::Button::new(text)).clicked();
                    in_db = ui
                        .add_enabled(ok, egui::Button::new(in_meine))
                        .on_hover_text("Eigene Symbole für alle Projekte (Datenbank)")
                        .clicked();
                    if let Some(m) = &e.meldung {
                        ui.colored_label(Color32::LIGHT_BLUE, m);
                    }
                });
            });
        // Tasten gehören dem Symbol-Editor, solange die Maus über dem Fenster ist
        self.sym.aktiv = match (fenster, ctx.pointer_hover_pos()) {
            (Some(f), Some(m)) => f.response.rect.contains(m),
            _ => false,
        };
        if ins_projekt {
            let s = self.sym.symbol.clone();
            let vorher = self.projekt.clone();
            let ergebnis = if self.projekt.symbole.contains_key(&s.name) {
                self.projekt
                    .symbol_ersetzen(s.clone())
                    .map(|n| format!("\"{}\" ersetzt ({n} Bauteile benutzen es)", s.name))
            } else {
                self.projekt
                    .symbol_hinzufuegen(s.clone())
                    .map(|()| format!("\"{}\" übernommen: Werkzeug Symbol ist bereit", s.name))
            };
            match ergebnis {
                Ok(m) => {
                    self.verlauf.merken(&vorher);
                    self.geaendert = true;
                    self.symbol_wahl = s.name.clone();
                    self.werkzeug = "Symbol";
                    self.gegenstueck_vergessen();
                    self.sym.meldung = Some(m);
                }
                Err(f) => self.sym.meldung = Some(f.to_string()),
            }
        }
        if in_db {
            let s = self.sym.symbol.clone();
            self.sym.meldung = Some(self.meine_symbole_speichern(&s));
        }
        if let Some(a) = bib_aktion {
            self.symbol_bibliothek(a);
        }
        self.sym.offen = offen;
    }
}
