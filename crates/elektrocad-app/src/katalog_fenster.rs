//! Fenster "Hersteller-Kataloge": Datei wählen, Vorschau ansehen, importieren.
//!
//! Der Import läuft im Hintergrund mit eigener Verbindung zur Datenbank. So lange
//! ist die Datenbank im Programm geschlossen, damit nichts auf sie warten muss.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use super::*;
use ecad_cli::katalog::{Bericht, importieren};
use ecad_io::katalog::{Optionen, Rolle, Vorschau, vorschau as katalog_vorschau};
use ecad_lib::KatalogEintrag;

/// Diese Spalten lassen sich bei CSV von Hand wählen.
const WAEHLBAR: [Rolle; 4] = [
    Rolle::Artikelnummer,
    Rolle::Bezeichnung,
    Rolle::Hersteller,
    Rolle::Klasse,
];

/// Zustand des Fensters.
#[derive(Default)]
pub(crate) struct KatalogFenster {
    pub(crate) offen: bool,
    pfad: Option<PathBuf>,
    optionen: Optionen,
    vorschau: Option<Vorschau>,
    /// Text und ob es ein Fehler ist
    meldung: Option<(String, bool)>,
    lauf: Option<Lauf>,
    kataloge: Vec<KatalogEintrag>,
    /// Löschen gedrückt: erst nachfragen
    loeschen: Option<i64>,
}

/// Laufender Import.
struct Lauf {
    post: Receiver<Nachricht>,
    abbruch: Arc<AtomicBool>,
    anzahl: usize,
    anteil: f32,
}

enum Nachricht {
    Stand(usize, f32),
    Fertig(Result<Bericht, String>),
}

impl KatalogFenster {
    pub(crate) fn laeuft(&self) -> bool {
        self.lauf.is_some()
    }

    /// Datei ansehen (ohne etwas zu speichern).
    pub(crate) fn datei_waehlen(&mut self, pfad: PathBuf) {
        self.offen = true;
        self.pfad = Some(pfad);
        self.optionen.spalten = None;
        self.ansehen();
        // Erkannte Spalten zum Ändern übernehmen
        if let Some(v) = self.vorschau.as_ref().filter(|v| !v.spalten.is_empty()) {
            self.optionen.spalten = Some(v.zuordnung.clone());
        }
    }

    fn ansehen(&mut self) {
        let Some(pfad) = &self.pfad else {
            return;
        };
        self.meldung = None;
        self.vorschau = match katalog_vorschau(pfad, &self.optionen, 3) {
            Ok(v) => Some(v),
            Err(e) => {
                self.meldung = Some((e, true));
                None
            }
        };
    }

    /// Warum der Import noch nicht starten kann.
    fn fehlt(&self) -> Option<&'static str> {
        let v = self.vorschau.as_ref()?;
        if !v.spalten.is_empty() && !v.zuordnung.contains_key(&Rolle::Artikelnummer) {
            return Some("Bitte die Spalte mit der Artikelnummer wählen");
        }
        if v.beispiele.iter().any(|a| a.hersteller.is_empty()) {
            return Some("Bitte den Hersteller eintragen, er steht nicht in der Datei");
        }
        None
    }
}

/// Ist das eine Katalog-Datei? (für "Datei ins Fenster ziehen")
pub(crate) fn ist_katalog(pfad: &Path) -> bool {
    pfad.extension().is_some_and(|e| {
        ["xml", "csv", "zip"]
            .iter()
            .any(|k| e.eq_ignore_ascii_case(k))
    })
}

impl ElektroCadApp {
    /// Liste der importierten Kataloge neu holen.
    pub(crate) fn kataloge_laden(&mut self) {
        self.db_oeffnen();
        if let Some(db) = &self.db {
            self.kat.kataloge = db.kataloge().unwrap_or_default();
        }
    }

    /// Import im Hintergrund starten.
    fn katalog_import_starten(&mut self, ctx: &egui::Context) {
        self.db_oeffnen(); // legt die Datei an, falls es sie noch nicht gibt
        let (Some(datei), Some(db_pfad)) = (self.kat.pfad.clone(), self.db_pfad.clone()) else {
            self.kat.meldung = self.db_meldung.clone().map(|m| (m, true));
            return;
        };
        self.db = None;
        self.kat.meldung = None;
        let optionen = self.kat.optionen.clone();
        let (senden, post) = channel();
        let abbruch = Arc::new(AtomicBool::new(false));
        let (halt, ctx) = (abbruch.clone(), ctx.clone());
        std::thread::spawn(move || {
            let ergebnis = ecad_lib::Datenbank::oeffnen(&db_pfad)
                .map_err(|e| e.to_string())
                .and_then(|db| {
                    importieren(&db, &datei, &optionen, &mut |anzahl, anteil| {
                        // Fenster zu = Empfänger weg: dann auch aufhören
                        let da = senden.send(Nachricht::Stand(anzahl, anteil)).is_ok();
                        ctx.request_repaint();
                        da && !halt.load(Ordering::Relaxed)
                    })
                });
            let _ = senden.send(Nachricht::Fertig(ergebnis));
            ctx.request_repaint();
        });
        self.kat.lauf = Some(Lauf {
            post,
            abbruch,
            anzahl: 0,
            anteil: 0.0,
        });
    }

    /// Nachrichten vom Import abholen.
    fn katalog_import_pruefen(&mut self) {
        let Some(lauf) = &mut self.kat.lauf else {
            return;
        };
        let ergebnis = loop {
            match lauf.post.try_recv() {
                Ok(Nachricht::Stand(anzahl, anteil)) => {
                    (lauf.anzahl, lauf.anteil) = (anzahl, anteil);
                }
                Ok(Nachricht::Fertig(e)) => break e,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    break Err("Import ist unerwartet beendet, nichts gespeichert".into());
                }
            }
        };
        self.kat.lauf = None;
        self.kat.meldung = Some(match ergebnis {
            Ok(b) => {
                (self.kat.vorschau, self.kat.pfad) = (None, None);
                (b.text(), false)
            }
            Err(e) => (e, true),
        });
        self.db_meldung = None;
        self.kataloge_laden();
        self.db_suchen();
    }

    pub(crate) fn katalog_fenster(&mut self, ctx: &egui::Context) {
        self.katalog_import_pruefen();
        let mut offen = self.kat.offen;
        egui::Window::new("Hersteller-Kataloge")
            .open(&mut offen)
            .default_width(520.0)
            .show(ctx, |ui| {
                if let Some(lauf) = &self.kat.lauf {
                    ui.label(format!("Import läuft: {} Artikel gelesen", lauf.anzahl));
                    ui.add(egui::ProgressBar::new(lauf.anteil).show_percentage());
                    if ui.button("Abbrechen").clicked() {
                        lauf.abbruch.store(true, Ordering::Relaxed);
                    }
                    ui.weak("Die Bauteil-Suche geht nach dem Import weiter.");
                    return;
                }
                self.katalog_datei(ui);
                ui.separator();
                self.katalog_liste(ui);
            });
        self.kat.offen = offen;
    }

    /// Oberer Teil: Datei wählen, Vorschau, Import-Knopf.
    fn katalog_datei(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button("Datei wählen …").clicked()
                && let Some(p) = rfd::FileDialog::new()
                    .set_title("Hersteller-Katalog wählen")
                    .add_filter("Kataloge (BMEcat, CSV, ZIP)", &["xml", "csv", "txt", "zip"])
                    .pick_file()
            {
                self.kat.datei_waehlen(p);
            }
            match &self.kat.pfad {
                Some(p) => ui.label(datei::kurzname(p)),
                None => ui.weak("BMEcat (.xml), CSV oder ZIP. Oder Datei ins Fenster ziehen."),
            };
        });
        if let Some((text, fehler)) = &self.kat.meldung {
            let farbe = if *fehler {
                egui::Color32::LIGHT_RED
            } else {
                egui::Color32::LIGHT_GREEN
            };
            ui.colored_label(farbe, text);
        }
        let Some(v) = self.kat.vorschau.clone() else {
            return;
        };
        let mut neu_ansehen = false;
        egui::Grid::new("katalog_vorschau")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("Katalog");
                ui.label(format!("{} ({})", v.kopf.name, v.kopf.format));
                ui.end_row();
                ui.label("Hersteller");
                let feld = egui::TextEdit::singleline(&mut self.kat.optionen.hersteller)
                    .hint_text("nur, wenn er in der Datei fehlt");
                neu_ansehen |= ui.add(feld).changed();
                ui.end_row();
                if let Some(z) = &mut self.kat.optionen.spalten {
                    for rolle in WAEHLBAR {
                        ui.label(format!("Spalte {}", rolle.name()));
                        neu_ansehen |= spalten_wahl(ui, rolle, &v.spalten, z);
                        ui.end_row();
                    }
                }
            });
        if !v.beispiele.is_empty() {
            ui.weak("Die ersten Artikel:");
            egui::Grid::new("katalog_beispiele")
                .num_columns(3)
                .striped(true)
                .show(ui, |ui| {
                    for a in &v.beispiele {
                        ui.label(&a.nummer);
                        ui.label(a.bezeichnung.chars().take(50).collect::<String>());
                        ui.label(&a.hersteller);
                        ui.end_row();
                    }
                });
        }
        let fehlt = self.kat.fehlt();
        let knopf = ui.add_enabled(fehlt.is_none(), egui::Button::new("Importieren"));
        if let Some(grund) = fehlt {
            ui.colored_label(egui::Color32::LIGHT_YELLOW, grund);
        }
        if knopf.clicked() {
            self.katalog_import_starten(ui.ctx());
        }
        if neu_ansehen {
            self.kat.ansehen();
        }
    }

    /// Unterer Teil: importierte Kataloge.
    fn katalog_liste(&mut self, ui: &mut egui::Ui) {
        ui.strong("Importierte Kataloge");
        if self.kat.kataloge.is_empty() {
            ui.weak("Noch keiner.");
        }
        let mut weg = None;
        egui::Grid::new("katalog_liste")
            .num_columns(4)
            .striped(true)
            .show(ui, |ui| {
                for k in &self.kat.kataloge {
                    ui.label(&k.name)
                        .on_hover_text(format!("{} aus {}", k.format, k.quelle));
                    ui.label(format!("{} Artikel", k.artikel));
                    ui.label(&k.importiert);
                    if self.kat.loeschen != Some(k.id) {
                        if ui.button("Löschen").clicked() {
                            self.kat.loeschen = Some(k.id);
                        }
                    } else {
                        ui.horizontal(|ui| {
                            if ui.button("Wirklich löschen").clicked() {
                                weg = Some(k.id);
                            }
                            if ui.button("Nein").clicked() {
                                self.kat.loeschen = None;
                            }
                        });
                    }
                    ui.end_row();
                }
            });
        ui.weak(
            "Kataloge gibt es beim Hersteller (Suchwort: BMEcat oder Artikelstammdaten). \
             Preise werden nicht übernommen. Symbole sind Vorschläge: bitte prüfen.",
        );
        if let (Some(id), Some(db)) = (weg, &self.db) {
            self.kat.loeschen = None;
            self.kat.meldung = Some(match db.katalog_loeschen(id) {
                Ok(n) => (format!("Katalog gelöscht ({n} Artikel)"), false),
                Err(e) => (e.to_string(), true),
            });
            self.kataloge_laden();
            self.db_suchen();
        }
    }
}

/// Auswahl, welche Spalte die Rolle hat. `true` = geändert.
fn spalten_wahl(
    ui: &mut egui::Ui,
    rolle: Rolle,
    spalten: &[String],
    z: &mut ecad_io::katalog::Zuordnung,
) -> bool {
    let alt = z.get(&rolle).copied();
    let mut neu = alt;
    let name = |i: Option<usize>| match i.and_then(|i| spalten.get(i)) {
        Some(s) => s.as_str(),
        None => "(keine)",
    };
    egui::ComboBox::from_id_salt(rolle.name())
        .selected_text(name(alt))
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut neu, None, "(keine)");
            for i in 0..spalten.len() {
                ui.selectable_value(&mut neu, Some(i), name(Some(i)));
            }
        });
    if neu == alt {
        return false;
    }
    match neu {
        Some(i) => z.insert(rolle, i),
        None => z.remove(&rolle),
    };
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn warten(app: &mut ElektroCadApp) {
        let ende = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while app.kat.laeuft() {
            assert!(std::time::Instant::now() < ende, "Import hängt");
            app.katalog_import_pruefen();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    #[test]
    fn import_im_hintergrund_und_suche() {
        let o = std::env::temp_dir().join(format!("ecad-app-kat-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&o);
        std::fs::create_dir_all(&o).unwrap();
        let datei = o.join("teile.csv");
        std::fs::write(&datei, "Nr;Bezeichnung\nX-9;Schütz 24 V DC\n").unwrap();
        let mut app = ElektroCadApp::neu();
        let db_pfad = o.join("bauteile.db");
        app.db = Some(ecad_lib::Datenbank::oeffnen(&db_pfad).unwrap());
        app.db_pfad = Some(db_pfad);

        // Erst fehlt die Spalte, dann der Hersteller
        app.kat.datei_waehlen(datei);
        assert!(app.kat.fehlt().unwrap().contains("Artikelnummer"));
        let z = app.kat.optionen.spalten.as_mut().unwrap();
        z.insert(Rolle::Artikelnummer, 0);
        app.kat.ansehen();
        assert!(app.kat.fehlt().unwrap().contains("Hersteller"));
        app.kat.optionen.hersteller = "Muster AG".into();
        app.kat.ansehen();
        assert_eq!(app.kat.fehlt(), None);

        app.katalog_import_starten(&egui::Context::default());
        // Während des Imports bleibt die Datenbank zu
        app.db_oeffnen();
        assert!(app.db.is_none());
        warten(&mut app);
        let (text, fehler) = app.kat.meldung.clone().unwrap();
        assert!(!fehler && text.contains("1 neu"), "{text}");
        assert_eq!(app.kat.kataloge[0].artikel, 1);
        let t = app.db.as_ref().unwrap().suchen("x9").unwrap();
        assert_eq!((t.len(), t[0].symbol.as_str()), (1, "spule"));
        let _ = std::fs::remove_dir_all(&o);
    }

    #[test]
    fn dateiart_beim_hineinziehen() {
        assert!(ist_katalog(Path::new("a/Katalog.XML")));
        assert!(!ist_katalog(Path::new("Device.kicad_sym")));
        assert!(!ist_katalog(Path::new("ordner")));
    }
}
