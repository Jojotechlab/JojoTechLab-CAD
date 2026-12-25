//! Fenster "Symbol-Editor": eigene Symbole zeichnen, Pins setzen, speichern.

use eframe::egui;
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

use ecad_core::{Form, Laenge, PinArt, Punkt, SymbolArt, SymbolDef};
use ecad_editor::Verlauf;
use ecad_editor::symbol_editor::{self as se, Element};

mod bedienung;
mod bibliothek;
mod fenster;
mod flaeche;

/// Zeichen-Werkzeuge im Symbol-Editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SWerkzeug {
    Auswahl,
    Linie,
    Rechteck,
    Kreis,
    Bogen,
    Text,
    Pin,
}

impl SWerkzeug {
    const ALLE: [SWerkzeug; 7] = [
        SWerkzeug::Auswahl,
        SWerkzeug::Linie,
        SWerkzeug::Rechteck,
        SWerkzeug::Kreis,
        SWerkzeug::Bogen,
        SWerkzeug::Text,
        SWerkzeug::Pin,
    ];

    /// Taste, mit der man das Werkzeug wählt.
    fn taste(self) -> egui::Key {
        match self {
            SWerkzeug::Auswahl => egui::Key::A,
            SWerkzeug::Linie => egui::Key::L,
            SWerkzeug::Rechteck => egui::Key::E,
            SWerkzeug::Kreis => egui::Key::K,
            SWerkzeug::Bogen => egui::Key::B,
            SWerkzeug::Text => egui::Key::T,
            SWerkzeug::Pin => egui::Key::P,
        }
    }

    fn name(self) -> &'static str {
        match self {
            SWerkzeug::Auswahl => "Auswahl",
            SWerkzeug::Linie => "Linie",
            SWerkzeug::Rechteck => "Rechteck",
            SWerkzeug::Kreis => "Kreis",
            SWerkzeug::Bogen => "Bogen",
            SWerkzeug::Text => "Text",
            SWerkzeug::Pin => "Pin",
        }
    }

    fn hilfe(self) -> &'static str {
        match self {
            SWerkzeug::Auswahl => {
                "Klick = markieren (Umschalt = mehrere), ziehen = verschieben, Rahmen ziehen = mehrere. R drehen, H/V spiegeln, F füllen, Strg+C/V/D, Pfeile schieben"
            }
            SWerkzeug::Linie => "Punkte klicken, Doppelklick/Enter = fertig, Esc = abbrechen",
            SWerkzeug::Rechteck => "Erste Ecke, dann zweite Ecke klicken",
            SWerkzeug::Kreis => "Mitte klicken, dann Rand klicken",
            SWerkzeug::Bogen => {
                "Mitte klicken, dann Anfang, dann Ende (läuft gegen den Uhrzeigersinn)"
            }
            SWerkzeug::Text => "Text oben eingeben, dann ins Bild klicken",
            SWerkzeug::Pin => {
                "Anschluss setzen (Pin-Raster oben wählbar, am Linienende rastet er ein). Nummer, Name, Art rechts in der Liste"
            }
        }
    }
}

/// Was beim Ziehen mit der Maus gerade passiert.
enum Ziehen {
    /// Auswahl verschieben. `vorher` = Stand vor dem Ziehen (für Rückgängig).
    Verschieben { start: Punkt, vorher: SymbolDef },
    /// Auswahl-Rahmen aufziehen.
    Rahmen { start: Punkt },
}

/// Zustand des Symbol-Editors.
pub struct SymbolEditor {
    pub offen: bool,
    pub symbol: SymbolDef,
    werkzeug: SWerkzeug,
    /// Punkte der Form, die gerade entsteht
    punkte: Vec<Punkt>,
    text: String,
    /// Markierte Elemente (mehrere möglich)
    auswahl: Vec<Element>,
    /// Zwischenablage (Strg+C / Strg+V)
    ablage: se::Ablage,
    verlauf: Verlauf<SymbolDef>,
    /// Textfeld, für das schon ein Rückgängig-Schritt gemerkt ist
    text_feld: Option<egui::Id>,
    pub meldung: Option<String>,
    /// Pixel pro mm
    zoom: f32,
    /// Verschiebung der Ansicht in Pixeln (Ursprung zur Flächenmitte)
    versatz: Vec2,
    /// Gitterpunkte zeigen
    gitter: bool,
    /// Fang für Grafik in mm (Pins: eigenes Pin-Raster)
    fang_mm: f64,
    ziehen: Option<Ziehen>,
    /// Maus ist über dem Fenster: dann gehören die Tasten dem Symbol-Editor
    pub aktiv: bool,
    /// Beim nächsten Bild auf das Symbol einpassen
    einpassen: bool,
    /// Neue Rechtecke, Kreise und geschlossene Linien gefüllt zeichnen
    gefuellt: bool,
    /// Raster für Pins: 2,5 mm (Standard), 1,25 mm oder 0,5 mm
    pin_raster: Laenge,
    /// Liste der Tastenkürzel zeigen (F1)
    hilfe_offen: bool,
    /// Bibliothek: nur eigene Symbole speichern
    nur_eigene: bool,
    /// Bibliothek laden: gleichnamige Symbole ersetzen
    ersetzen: bool,
}

/// Start-Zoom: Pixel pro mm.
const ZOOM_START: f32 = 14.0;
const ZOOM_MIN: f32 = 2.0;
const ZOOM_MAX: f32 = 80.0;
/// Fang-Stufen für Grafik in mm.
const FANG_STUFEN: [f64; 4] = [0.5, 1.25, 2.5, 5.0];

impl SymbolEditor {
    pub fn neu() -> Self {
        SymbolEditor {
            offen: false,
            symbol: se::leer("mein_symbol", "X"),
            werkzeug: SWerkzeug::Linie,
            punkte: Vec::new(),
            text: "M".into(),
            auswahl: Vec::new(),
            ablage: se::Ablage::default(),
            verlauf: Verlauf::neu(),
            text_feld: None,
            meldung: None,
            zoom: ZOOM_START,
            versatz: Vec2::ZERO,
            gitter: true,
            fang_mm: 1.25,
            ziehen: None,
            aktiv: false,
            einpassen: false,
            gefuellt: false,
            pin_raster: se::SYMBOL_RASTER,
            hilfe_offen: false,
            nur_eigene: true,
            ersetzen: false,
        }
    }

    /// Symbol zum Bearbeiten laden.
    pub fn laden(&mut self, symbol: SymbolDef) {
        // Pin-Raster passend zum Symbol: das gröbste, auf dem alle Pins liegen
        self.pin_raster = se::PIN_RASTER_STUFEN
            .into_iter()
            .find(|r| {
                symbol
                    .pins
                    .iter()
                    .all(|p| p.position.auf_raster(*r) == p.position)
            })
            .unwrap_or(se::SYMBOL_RASTER);
        self.symbol = symbol;
        self.punkte.clear();
        self.auswahl.clear();
        self.ziehen = None;
        self.verlauf = Verlauf::neu();
        self.text_feld = None;
        self.meldung = None;
        self.einpassen = true;
    }

    /// Rückgängig für Textfelder: ein Schritt pro Feld, nicht pro Buchstabe.
    fn text_merken(&mut self, feld: egui::Id, vorher: &SymbolDef) {
        if self.text_feld != Some(feld) {
            self.verlauf.merken(vorher);
            self.text_feld = Some(feld);
        }
    }

    fn aendern(&mut self, f: impl FnOnce(&mut SymbolDef)) {
        self.text_feld = None;
        self.verlauf.merken(&self.symbol);
        f(&mut self.symbol);
    }

    fn form_fertig(&mut self, form: Form) {
        // "gefüllt" an: Rechteck/Kreis/Linienzug als gefüllte Form speichern
        let form = match (self.gefuellt, form.fuellung_umschalten()) {
            (true, Some(voll)) if voll.ist_gefuellt() => voll,
            _ => form,
        };
        self.aendern(|s| s.grafik.push(form));
        self.punkte.clear();
    }

    fn fang(&self) -> Laenge {
        Laenge::mm_f(self.fang_mm)
    }

    /// Rückgängig / Wiederholen. Die Auswahl passt danach evtl. nicht mehr: leeren.
    fn zurueck(&mut self, vor: bool) {
        if vor {
            self.verlauf.wiederholen(&mut self.symbol);
        } else {
            self.verlauf.rueckgaengig(&mut self.symbol);
        }
        self.auswahl.clear();
        self.ziehen = None;
        self.text_feld = None;
    }

    /// Auswahl drehen (leer = ganzes Symbol um den Ursprung).
    fn drehen(&mut self) {
        let a = self.auswahl.clone();
        let r = self.pin_raster;
        self.aendern(|s| se::drehen(s, &a, r));
    }

    /// Füllung der Auswahl an/aus.
    fn fuellung(&mut self) {
        let a = self.auswahl.clone();
        let mut neu = self.symbol.clone();
        if se::fuellung_umschalten(&mut neu, &a) > 0 {
            self.verlauf.merken(&self.symbol);
            self.symbol = neu;
        } else {
            self.meldung =
                Some("Füllung geht nur bei Rechteck, Kreis und Linie mit 3+ Punkten".into());
        }
    }

    fn spiegeln(&mut self, waagrecht: bool) {
        let a = self.auswahl.clone();
        let r = self.pin_raster;
        self.aendern(|s| se::spiegeln(s, &a, waagrecht, r));
    }

    /// Auswahl mit den Pfeiltasten schieben.
    fn schieben(&mut self, dx: i64, dy: i64) {
        if self.auswahl.is_empty() {
            return;
        }
        let schritt = if se::hat_pins(&self.auswahl) {
            self.pin_raster
        } else {
            self.fang()
        };
        let delta = Punkt::neu(Laenge(schritt.0 * dx), Laenge(schritt.0 * dy));
        let a = self.auswahl.clone();
        let r = self.pin_raster;
        self.aendern(|s| se::verschieben(s, &a, delta, r));
    }

    fn kopieren(&mut self, ctx: &egui::Context) -> bool {
        if self.auswahl.is_empty() {
            return false;
        }
        self.ablage = se::kopieren(&self.symbol, &self.auswahl);
        // Etwas in die System-Ablage legen, sonst meldet egui kein "Einfügen"
        ctx.copy_text(format!(
            "JojoTechLab CAD: {} Formen, {} Pins",
            self.ablage.formen.len(),
            self.ablage.pins.len()
        ));
        true
    }

    /// Ablage einfügen, um 2,5 mm versetzt. Die neuen Teile sind danach markiert.
    fn einfuegen(&mut self) {
        if self.ablage.ist_leer() {
            return;
        }
        let ablage = self.ablage.clone();
        let mut neu = Vec::new();
        let r = self.pin_raster;
        self.aendern(|s| neu = se::einfuegen(s, &ablage, Punkt::mm_f(2.5, 2.5), r));
        // Nächstes Einfügen wieder ein Stück weiter
        self.ablage = se::kopieren(&self.symbol, &neu);
        self.auswahl = neu;
        self.werkzeug = SWerkzeug::Auswahl;
    }

    /// Zoom um den Bildpunkt `um` (relativ zur Flächenmitte) ändern.
    fn zoomen(&mut self, faktor: f32, um: Vec2) {
        let neu = (self.zoom * faktor).clamp(ZOOM_MIN, ZOOM_MAX);
        let f = neu / self.zoom;
        // Punkt unter der Maus bleibt stehen
        self.versatz = um - (um - self.versatz) * f;
        self.zoom = neu;
    }

    /// Ansicht so einstellen, dass das ganze Symbol in die Fläche passt.
    fn ansicht_einpassen(&mut self, groesse: Vec2) {
        let alles = se::alle(&self.symbol);
        let Some((a, b)) = se::rahmen(&self.symbol, &alles) else {
            self.zoom = ZOOM_START;
            self.versatz = Vec2::ZERO;
            return;
        };
        let breite = ((b.x.0 - a.x.0) as f64 / 1e6) as f32 + 10.0;
        let hoehe = ((b.y.0 - a.y.0) as f64 / 1e6) as f32 + 10.0;
        self.zoom = (groesse.x / breite)
            .min(groesse.y / hoehe)
            .clamp(ZOOM_MIN, ZOOM_MAX);
        let mx = ((a.x.0 + b.x.0) as f64 / 2e6) as f32;
        let my = ((a.y.0 + b.y.0) as f64 / 2e6) as f32;
        self.versatz = -Vec2::new(mx, my) * self.zoom;
    }
}

fn art_name(a: SymbolArt) -> &'static str {
    match a {
        SymbolArt::Allgemein => "Allgemein",
        SymbolArt::Spule => "Spule",
        SymbolArt::Schliesser => "Schließer",
        SymbolArt::Oeffner => "Öffner",
        SymbolArt::Klemme => "Klemme",
        SymbolArt::Unterbrechung => "Unterbrechung",
    }
}

/// Alle Tastenkürzel des Symbol-Editors (für die Hilfe-Liste).
const KUERZEL: [(&str, &str); 22] = [
    ("A", "Auswahl"),
    ("L", "Linie"),
    ("E", "Rechteck"),
    ("K", "Kreis"),
    ("B", "Bogen"),
    ("T", "Text"),
    ("P", "Pin"),
    ("Enter / Doppelklick", "Linie fertig"),
    ("Esc", "Abbrechen, Auswahl leeren"),
    ("Entf", "Auswahl löschen"),
    ("Umschalt+Klick", "Zur Auswahl dazu / weg"),
    ("Strg+A", "Alles markieren"),
    ("Strg+C / X / V", "Kopieren / Ausschneiden / Einfügen"),
    ("Strg+D", "Duplizieren"),
    ("Strg+Z / Strg+Y", "Rückgängig / Wiederholen"),
    ("R", "Drehen 90°"),
    ("H / V", "Spiegeln links-rechts / oben-unten"),
    ("F", "Füllung an/aus"),
    ("Pfeiltasten", "Auswahl schieben"),
    ("+ / − / 0", "Zoom größer / kleiner / einpassen"),
    ("G", "Gitter an/aus"),
    ("F1", "Diese Liste an/aus"),
];
