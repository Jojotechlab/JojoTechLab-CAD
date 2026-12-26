//! JojoTechLab CAD: das Programm mit Fenster (egui).
//!
//! Aufbau nach Variante B "Modul-Reiter":
//! - oben: Reiter Haus / Schaltschrank / Platine, darunter Werkzeuge des Moduls
//! - links: Projektbaum (Blätter, Bauteile)
//! - Mitte: Zeichenfläche (Raster, Potenzialschienen, Bauteile, Leitungen)
//! - unten: Meldungen (Netzliste) und Statuszeile
//!
//! Etappe 5: Anzeigen, Zoomen, Verschieben. Zeichnen kommt in Etappe 6.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] // kein Konsolenfenster unter Windows

mod anschluss_felder;
mod aufbau_fenster;
mod aufbau_teile;
mod ausgabe;
mod bauteil_suche;
mod bauteil_zusatz;
mod bauteile;
mod bedienung;
mod berechnen;
mod bmk_fenster;
mod datei;
mod eigenschaften;
mod eingabe;
mod einstellungen;
mod footprint_bild;
mod footprint_fenster;
mod formblatt_dialog;
mod formblatt_ebene;
mod formblatt_eigenschaften;
mod formblatt_flaeche;
mod formblatt_menue;
mod gemerkt;
mod gruppe;
mod haus_protokoll;
mod hilfe;
mod kabel_fenster;
mod katalog_fenster;
mod klemmen_fenster;
mod leisten;
mod leitungen_fenster;
mod live;
mod makro_fenster;
mod malen;
mod markierung;
mod mehr;
mod meine_symbole;
mod meldungen;
#[cfg(test)]
mod messen;
mod platine_bild;
mod platine_drc;
mod platine_export;
mod platine_fenster;
mod platine_flaeche;
mod platine_flaechen;
mod platine_kupfer_bild;
mod platine_kupfer_leiste;
mod platine_rechnung;
mod platine_routen;
mod programm_fenster;
mod pruefen_fenster;
mod querverweise_fenster;
mod reiter;
mod seitenleiste;
mod sicherung;
mod simulation_fenster;
mod skala;
mod sps_fenster;
mod start;
mod stromkreise;
mod stueck_artikel;
mod stueckliste_fenster;
mod stufen;
mod suchen_fenster;
mod symbol_fenster;
mod tabelle;
mod text_werkzeug;
mod vergleich_fenster;
mod vorschau;
mod werkzeugleiste;
mod zeichenflaeche;
mod zeilen;
mod zuletzt;

use eframe::egui;
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

use ecad_core::variablen::Kontext;
use std::collections::{BTreeMap, HashMap};

use ecad_core::potenziale::SCHIENEN_ABSTAND;
use ecad_core::{
    Art, Farbe, Form, Id, KlemmenEintrag, KontaktEintrag, Laenge, NetzSpeicher, Netzliste,
    Potenzial, Projekt, Punkt, SchienenSatz, SchienenVerweis, Schriftfeld, SymbolArt, netzliste,
    seitenverweis,
};
use ecad_editor::{Ansicht, BildPunkt, ProjektVerlauf, Treffer, rechtwinklig, treffer};
use ecad_format::vorlage;
use start::{fenster_groesse, start_ansicht};
use stufen::{Funktion, GRUND_WERKZEUGE, Modul};

/// Fang-Raster des Plans (Standard bei Schaltplänen).
const RASTER: Laenge = Laenge(2_500_000); // 2,5 mm

/// Mehr Rasterpunkte zeichnen wir nicht (Schutz bei sehr großen Flächen).
const RASTER_MAX_PUNKTE: i64 = 40_000;

struct ElektroCadApp {
    modul: Modul,
    /// Stufe und eingeschaltete Module
    programm: ecad_format::programm::Programm,
    programm_fenster: programm_fenster::ProgrammFenster,
    werkzeug: &'static str,
    projekt: Projekt,
    blatt: Id,
    ansicht: Ansicht,
    netze: Netzliste,
    /// Netzlisten aller Blätter: nur geänderte Blätter werden neu berechnet
    netz_speicher: NetzSpeicher,
    /// Plan-Stand, zu dem Prüfungen und Klemmen gehören (siehe `berechnen`)
    berechnet: Option<berechnen::Stand>,
    /// Zählt jede Neuberechnung (siehe `plan_nummer`)
    plan_nr: u64,
    /// Zeilenhöhen der langen Listen: Meldungen, Bauteile, Klemmenleisten
    zeilen: [zeilen::Zeilen; 3],
    /// Verbundene Potenziale im ganzen Projekt (Kurzschluss, Zweige)
    verbund_befunde: Vec<ecad_core::verbund::VerbundBefund>,
    maus_welt: Option<Punkt>,
    /// Beim ersten Bild den Plan einpassen.
    eingepasst: bool,
    /// Eigenschaften-Leiste rechts sichtbar?
    eigenschaften_offen: bool,
    /// Spalten/Zeilen-Linien über das Blatt zeichnen
    gitter_zeigen: bool,
    /// Meldung in der Vorlage (Fehler oder "Gespeichert")
    vorlage_meldung: Option<String>,
    /// Name zum Speichern einer Vorlage
    vorlage_name: String,
    /// Eigene Vorlagen aus dem Vorlagen-Ordner
    vorlagen: Vec<(vorlage::VorlagenDatei, std::path::PathBuf)>,
    /// Eingabefeld für eine neue Variable
    neue_variable: String,
    /// Heutiges Datum für {datum}
    heute: String,
    /// Potenzial für "+ Schiene" und Höhe in mm
    neue_schiene: String,
    neue_schiene_y: f64,
    /// Eingabefeld für ein neues Potenzial
    neues_potenzial: String,
    /// Potenzial → Blattnummern, auf denen es angeschlossen ist
    potenzial_blaetter: BTreeMap<String, Vec<usize>>,
    /// Ergebnis der Haus-Prüfregeln (H4)
    haus_befunde: Vec<modul_haus::pruefregeln::HausBefund>,
    /// Seitenverweise der Schienen auf dem aktuellen Blatt
    verweise: Vec<SchienenVerweis>,
    /// Kontaktspiegel je Spule auf dem aktuellen Blatt
    spiegel: HashMap<Id, Vec<KontaktEintrag>>,
    /// Querverweis je Kontakt auf dem aktuellen Blatt (z. B. "2.C3")
    querverweise: HashMap<Id, String>,
    /// Dasselbe, aber immer der automatische Verweis ("–" = keiner)
    querverweise_auto: HashMap<Id, String>,
    /// Klemmenplan: Leiste → Klemmen
    klemmen: BTreeMap<String, Vec<KlemmenEintrag>>,
    /// Modell geändert: Netze neu berechnen
    geaendert: bool,
    /// Rückgängig / Wiederholen
    verlauf: ProjektVerlauf,
    /// Einstellungs-Feld, für das schon ein Rückgängig-Schritt gemerkt ist
    einstellung_feld: Option<egui::Id>,
    /// Markiertes Objekt (Werkzeug "Auswahl")
    auswahl: Option<Treffer>,
    /// Bauteil wird gezogen: (Id, Abstand Maus → Bauteil-Ursprung)
    ziehen: Option<(Id, Punkt)>,
    /// Laufendes Verschieben (Maus oder Pfeiltasten): Stand beim Start
    verschiebung: Option<ecad_core::Verschiebung>,
    /// Stand vor dem Wechsel der Vorlage (für Rückgängig: Schienen aller Blätter)
    vor_vorlage: Option<Projekt>,
    /// Symbol für das Werkzeug "Symbol"
    symbol_wahl: String,
    /// Linke Leiste: gewählter Bereich (None = zugeklappt)
    bereich: Option<seitenleiste::Bereich>,
    /// Suchtext im Bereich "Symbole"
    symbol_suche: String,
    /// Leitungen, die auf dem aktuellen Blatt übereinanderliegen (Warnung)
    ueberlappungen: Vec<(Punkt, Punkt)>,
    /// Abzweige Leitung auf Leitung (dicker Punkt)
    verbindungspunkte: Vec<Punkt>,
    /// Anschluss (Pin/Leitungsende) unter der Maus: roter Kreis
    fang: Option<ecad_editor::fang::Anschluss>,
    /// Was beim Rechtsklick unter der Maus lag (für das Menü)
    kontext_treffer: Option<Treffer>,
    /// Punkte der Leitung, die gerade gezeichnet wird
    leitung_punkte: Vec<Punkt>,
    /// Erste Ecke beim Raum-Werkzeug
    raum_start: Option<Punkt>,
    /// Eingabefeld Kennzeichen des markierten Bauteils
    kennzeichen_text: String,
    /// Eingabefelder Anschlussnummern des markierten Bauteils
    anschluss_texte: Vec<String>,
    /// Meldung beim Bearbeiten (z. B. Kennzeichen doppelt)
    bearbeiten_meldung: Option<String>,
    /// Fenster "KiCad-Symbole importieren"
    import_offen: bool,
    import_pfad: String,
    /// Geladene Symbole mit Häkchen (übernehmen ja/nein)
    import_liste: Vec<(ecad_core::SymbolDef, bool)>,
    import_meldung: Vec<String>,
    /// Fenster "Bauteile" (Datenbank)
    db_offen: bool,
    /// Fenster "Stromkreise / Verteiler"
    kreise_offen: bool,
    /// Reiter Haus: Bilder-Leiste (Grundriss, Stromlaufplan, Bastel)
    haus_leiste: werkzeugleiste::HausLeiste,
    /// Reiter Schaltschrank: Leiste "Hauptstrom" statt "Steuerung"
    hauptstrom_leiste: bool,
    /// Fenster "Stückliste"
    stueck: stueckliste_fenster::StuecklisteFenster,
    bmk: bmk_fenster::BmkFenster,
    /// Fenster "Klemmenplan"
    klemmenplan: klemmen_fenster::KlemmenFenster,
    /// Fenster "Kabel"
    kabel: kabel_fenster::KabelFenster,
    /// Fenster "Leitungen"
    leitungen: leitungen_fenster::LeitungenFenster,
    /// Fenster "Prüfen & Berichte"
    pruefung: pruefen_fenster::PruefenFenster,
    /// Fenster "Schrank-Aufbau"
    aufbau: aufbau_fenster::AufbauFenster,
    /// Fenster "Querverweise"
    querverweis_fenster: querverweise_fenster::QuerverweiseFenster,
    /// Formblatt-Ebene (Rahmen, Schriftfeld, Logo zeichnen)
    fb: formblatt_ebene::FormblattEbene,
    /// Projektdatei (Pfad, ungespeichert?)
    datei: datei::DateiZustand,
    /// Zuletzt gesetzter Fenstertitel
    titel_alt: String,
    /// Symbol-Editor
    sym: symbol_fenster::SymbolEditor,
    /// Fenster "Footprints" (Platine)
    fp: footprint_fenster::FootprintFenster,
    /// Fenster "Platine" (Übernahme, Luftlinien)
    platinen: platine_fenster::PlatinenFenster,
    /// Eigene Symbole aus der Datenbank (in jedem Projekt)
    meine: meine_symbole::MeineSymbole,
    db: Option<ecad_lib::Datenbank>,
    db_pfad: Option<std::path::PathBuf>,
    suche: bauteil_suche::BauteilSuche,
    /// Fenster "Hersteller-Kataloge"
    kat: katalog_fenster::KatalogFenster,
    db_meldung: Option<String>,
    /// Symbole der Datenbank für die Vorschaubilder
    db_symbole: HashMap<String, ecad_core::SymbolDef>,
    /// Kleine Extras: Gruppe, Ebenen, Lineal, Suche … (siehe `mehr`)
    mehr: mehr::Mehr,
    /// Gewähltes Datenbank-Teil für das nächste Setzen: (Symbol, Kennbuchstabe, Artikel)
    artikel_wahl: Option<(String, String, ecad_core::Artikel)>,
}

impl ElektroCadApp {
    fn neu() -> Self {
        let (mut projekt, blatt) = ecad_lib::beispiel::schalter_lampe();
        // Blatt 4: Hausinstallation (Grundriss), 5: Bastelschaltung mit LED,
        // 6+7: Motor im Schaltschrank, 8: Stromlaufplan zu Blatt 4, verknüpft
        let _ = modul_haus::beispiel_blatt(&mut projekt);
        let _ = modul_haus::bastel::beispiel_blatt(&mut projekt);
        let _ = modul_schrank::beispiel_blatt(&mut projekt);
        let _ = modul_haus::stromlaufplan::beispiel_blatt(&mut projekt);
        let netze = netzliste(&projekt, blatt).unwrap_or_default();
        let mut app = ElektroCadApp {
            modul: Modul::Schaltschrank,
            programm: Default::default(),
            programm_fenster: Default::default(),
            werkzeug: "Auswahl",
            projekt,
            blatt,
            ansicht: Ansicht::default(),
            netze,
            netz_speicher: Default::default(),
            berechnet: None,
            plan_nr: 0,
            zeilen: Default::default(),
            verbund_befunde: Vec::new(),
            maus_welt: None,
            eingepasst: false,
            eigenschaften_offen: true,
            gitter_zeigen: std::env::var("ELEKTROCAD_GITTER").is_ok(),
            vorlage_meldung: None,
            vorlage_name: String::new(),
            vorlagen: vorlage::vorlagen_ordner()
                .map(|o| vorlage::vorlagen_auflisten(&o))
                .unwrap_or_default(),
            neue_variable: String::new(),
            heute: ecad_core::variablen::heute(),
            neue_schiene: "L1".into(),
            neue_schiene_y: 100.0,
            neues_potenzial: String::new(),
            potenzial_blaetter: BTreeMap::new(),
            haus_befunde: Vec::new(),
            verweise: Vec::new(),
            spiegel: HashMap::new(),
            querverweise: HashMap::new(),
            querverweise_auto: HashMap::new(),
            klemmen: BTreeMap::new(),
            geaendert: false,
            verlauf: ProjektVerlauf::neu(),
            einstellung_feld: None,
            auswahl: None,
            ziehen: None,
            verschiebung: None,
            vor_vorlage: None,
            symbol_wahl: "schliesser".into(),
            // Für Screenshots: ELEKTROCAD_BEREICH=symbole
            bereich: Some(match std::env::var("ELEKTROCAD_BEREICH").as_deref() {
                Ok("symbole") => seitenleiste::Bereich::Symbole,
                _ => seitenleiste::Bereich::Projekt,
            }),
            symbol_suche: String::new(),
            ueberlappungen: Vec::new(),
            verbindungspunkte: Vec::new(),
            fang: None,
            kontext_treffer: None,
            leitung_punkte: Vec::new(),
            raum_start: None,
            kennzeichen_text: String::new(),
            anschluss_texte: Vec::new(),
            bearbeiten_meldung: None,
            import_offen: false,
            import_pfad: String::new(),
            import_liste: Vec::new(),
            import_meldung: Vec::new(),
            db_offen: false,
            kreise_offen: std::env::var("ELEKTROCAD_STROMKREISE").is_ok(),
            haus_leiste: werkzeugleiste::HausLeiste::neu(),
            hauptstrom_leiste: std::env::var("ELEKTROCAD_HAUPTSTROM").is_ok(),
            fb: Default::default(),
            datei: datei::DateiZustand::default(),
            titel_alt: String::new(),
            stueck: stueckliste_fenster::StuecklisteFenster {
                offen: std::env::var("ELEKTROCAD_STUECKLISTE").is_ok(),
                ..Default::default()
            },
            bmk: bmk_fenster::BmkFenster::neu(),
            klemmenplan: klemmen_fenster::KlemmenFenster::neu(),
            kabel: kabel_fenster::KabelFenster::neu(),
            leitungen: leitungen_fenster::LeitungenFenster::neu(),
            querverweis_fenster: querverweise_fenster::QuerverweiseFenster::neu(),
            aufbau: aufbau_fenster::AufbauFenster::neu(),
            pruefung: pruefen_fenster::PruefenFenster::neu(),
            sym: symbol_fenster::SymbolEditor::neu(),
            fp: footprint_fenster::FootprintFenster::neu(),
            platinen: platine_fenster::PlatinenFenster::neu(),
            meine: Default::default(),
            db: None,
            db_pfad: None,
            suche: Default::default(),
            kat: Default::default(),
            db_meldung: None,
            db_symbole: HashMap::new(),
            mehr: Default::default(),
            artikel_wahl: None,
        };
        app.neu_berechnen();
        // Für Tests und Screenshots: Import-Fenster mit Datei öffnen
        if let Ok(pfad) = std::env::var("ELEKTROCAD_IMPORT") {
            app.import_offen = true;
            app.import_pfad = pfad;
            app.import_laden();
        }
        // Projektdatei beim Start öffnen (für Tests und Screenshots)
        if let Some(pfad) = std::env::var_os("ELEKTROCAD_DATEI") {
            app.oeffnen(std::path::Path::new(&pfad));
        }
        // Für Tests und Screenshots: Symbol-Editor mit Symbol öffnen
        if let Ok(name) = std::env::var("ELEKTROCAD_SYMBOL_EDITOR") {
            app.sym.offen = true;
            if let Some(s) = app.projekt.symbole.get(&name) {
                app.sym.laden(s.clone());
            }
        }
        app.bauteile_aus_umgebung();
        // Für Screenshots: ELEKTROCAD_OEFFNEN=Simulation,Bausteine
        let auf = std::env::var("ELEKTROCAD_OEFFNEN").unwrap_or_default();
        for f in Funktion::ALLE {
            if auf.split(',').any(|n| n == format!("{f:?}")) {
                app.fenster_oeffnen(f);
            }
        }
        app
    }

    /// Art des Symbols eines Bauteils.
    fn art_von(&self, teil: &ecad_core::Bauteil) -> SymbolArt {
        self.projekt
            .symbole
            .get(&teil.symbol)
            .map(|s| s.art)
            .unwrap_or_default()
    }

    /// Farbe eines Potenzials (schwarz, wenn unbekannt).
    fn potenzial_farbe(&self, name: &str) -> Color32 {
        self.projekt
            .potenzial(name)
            .map(|p| self.auf_papier(Color32::from_rgb(p.farbe.0, p.farbe.1, p.farbe.2)))
            .unwrap_or(self.linien_farbe())
    }

    /// Ganzes Blatt (Papier) in die Fläche einpassen.
    fn alles_zeigen(&mut self, flaeche: Rect) {
        let papier = self.projekt.format_von(self.blatt).papier();
        self.ansicht
            .einpassen(papier.min, papier.max, flaeche.width(), flaeche.height());
    }

    /// Auf ein anderes Blatt wechseln (Netzliste neu berechnen).
    fn blatt_wechseln(&mut self, id: Id) {
        if self.projekt.blatt(id).is_some() {
            // Anderes Blatt kann ein anderes Format haben: neu einpassen
            if self.projekt.format_von(id) != self.projekt.format_von(self.blatt) {
                self.eingepasst = false;
            }
            self.fb_zug_abbrechen();
            self.fb.leeren();
            if id != self.blatt {
                self.gruppe_leeren();
            }
            self.blatt = id;
            self.nach_blattwechsel_berechnen();
        }
    }
}

impl ElektroCadApp {
    /// Kontext für {variablen} auf dem aktuellen Blatt.
    fn kontext(&self) -> Kontext {
        ecad_core::blattbild::kontext(&self.projekt, self.blatt, &self.heute)
    }

    /// Aktuelle Vorlage + Schriftfeld in den Vorlagen-Ordner speichern.
    fn vorlage_speichern(&mut self) {
        let name = self.vorlage_name.trim().to_string();
        if name.is_empty() {
            self.vorlage_meldung = Some("Bitte einen Namen eingeben.".into());
            return;
        }
        let Some(ordner) = vorlage::vorlagen_ordner() else {
            self.vorlage_meldung = Some("Kein Vorlagen-Ordner gefunden.".into());
            return;
        };
        let datei = self.als_vorlage(name);
        self.vorlage_meldung = Some(match datei.speichern_in(&ordner) {
            Ok(pfad) => format!("Gespeichert: {}", pfad.display()),
            Err(e) => format!("Fehler: {e}"),
        });
        self.vorlagen = vorlage::vorlagen_auflisten(&ordner);
    }
}

/// Kleines Farbkästchen (z. B. für Potenziale), gut sichtbar auch auf dunklem Grund.
fn farbfeld(ui: &mut egui::Ui, farbe: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::hover());
    ui.painter().rect_filled(r, 2.0, farbe);
    ui.painter().rect_stroke(
        r,
        2.0,
        Stroke::new(1.0_f32, Color32::from_gray(200)),
        StrokeKind::Inside,
    );
}

/// Programm-Symbol für Titelleiste und Taskleiste.
fn programm_icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../icon/icon.png")).unwrap_or_default()
}

#[test]
fn programm_icon_laesst_sich_laden() {
    assert_eq!(programm_icon().width, 256);
}

fn main() -> eframe::Result {
    let optionen = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(format!("JojoTechLab CAD {}", ecad_core::VERSION))
            .with_icon(programm_icon())
            .with_inner_size(fenster_groesse()),
        ..Default::default()
    };
    eframe::run_native(
        "JojoTechLab CAD",
        optionen,
        Box::new(|_cc| {
            let mut app = ElektroCadApp::neu();
            app.programm_laden();
            Ok(Box::new(app))
        }),
    )
}
