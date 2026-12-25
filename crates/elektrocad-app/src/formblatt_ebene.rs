//! Formblatt-Ebene: Zustand und Befehle (Rahmen, Schriftfeld und Logo frei zeichnen).
//!
//! Solange die Ebene an ist, ist der Plan ausgeblendet und alle Werkzeuge
//! wirken nur auf das Formblatt. Jede Änderung geht mit Strg+Z zurück.

use ecad_core::formblatt::{Ausrichtung, FormElement, Formblatt};
use ecad_core::variablen::ersetzen;
use ecad_editor::formblatt_editor as fe;

use super::*;

/// Werkzeuge der Formblatt-Ebene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum FbWerkzeug {
    #[default]
    Auswahl,
    Linie,
    Rechteck,
    Kreis,
    Bogen,
    Text,
    Bild,
}

impl FbWerkzeug {
    pub const ALLE: [FbWerkzeug; 7] = [
        FbWerkzeug::Auswahl,
        FbWerkzeug::Linie,
        FbWerkzeug::Rechteck,
        FbWerkzeug::Kreis,
        FbWerkzeug::Bogen,
        FbWerkzeug::Text,
        FbWerkzeug::Bild,
    ];

    /// (Name, Tipp für die Statuszeile)
    pub fn text(self) -> (&'static str, &'static str) {
        match self {
            FbWerkzeug::Auswahl => (
                "Auswahl",
                "Klicken = markieren, ziehen = verschieben, Umschalt = mehrere, Entf = löschen",
            ),
            FbWerkzeug::Linie => (
                "Linie",
                "Ziehen = Linie, mit Umschalt genau waagerecht oder senkrecht",
            ),
            FbWerkzeug::Rechteck => ("Rechteck", "Von Ecke zu Ecke ziehen"),
            FbWerkzeug::Kreis => ("Kreis", "Von der Mitte nach außen ziehen"),
            FbWerkzeug::Bogen => ("Bogen", "Klicken: Mitte, Anfang, Ende"),
            FbWerkzeug::Text => ("Text", "Klicken = Text setzen, rechts den Inhalt schreiben"),
            FbWerkzeug::Bild => ("Bild / Logo", "Klicken = Bild setzen (PNG oder JPG)"),
        }
    }
}

/// Was die Maus gerade zieht.
pub(crate) enum Zug {
    /// Neue Form ab diesem Punkt
    Neu(Punkt),
    /// Auswahl-Rahmen ab diesem Punkt
    Rahmen(Punkt),
    /// Markierte Teile schieben: Start, schon geschoben, Stand vorher
    Schieben(Punkt, Punkt, Box<Projekt>),
    /// Anfass-Punkt ziehen: Element, Punkt-Nummer, Stand vorher
    Griff(usize, usize, Box<Projekt>),
}

/// Zustand der Formblatt-Ebene.
#[derive(Default)]
pub(crate) struct FormblattEbene {
    pub an: bool,
    pub werkzeug: FbWerkzeug,
    pub auswahl: Vec<usize>,
    pub zug: Option<Zug>,
    /// Bogen: schon geklickte Punkte
    pub punkte: Vec<Punkt>,
    pub fang: Fang,
    /// Zwischenablage
    ablage: Formblatt,
    /// Geladenes Bild, das der nächste Klick setzt (Name, Bild)
    pub bild_wahl: Option<(String, ecad_core::formblatt::Bild)>,
    /// Textfeld rechts bekommt den Tastatur-Fokus
    pub text_fokus: bool,
    /// Dialog "Automatisch erzeugen"
    pub dialog: Option<formblatt_dialog::ErzeugenDialog>,
    /// Bilder als Texturen (Schlüssel = Hash der Bilddaten)
    pub texturen: std::cell::RefCell<HashMap<u64, Option<egui::TextureHandle>>>,
}

/// Fang-Raster der Ebene, einstellbar.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Fang(pub Laenge);

impl Fang {
    pub const ALLE: [Fang; 4] = [
        Fang(Laenge(500_000)),
        Fang(Laenge(1_000_000)),
        Fang(Laenge(2_500_000)),
        Fang(Laenge(5_000_000)),
    ];

    pub fn name(self) -> String {
        format!("{} mm", self.0.als_mm()).replace('.', ",")
    }
}

impl Default for Fang {
    fn default() -> Self {
        // Das Schriftfeld liegt auf halben Millimetern
        Fang(Laenge(500_000))
    }
}

impl FormblattEbene {
    /// Auswahl und laufende Eingaben vergessen (z. B. anderes Blatt).
    pub fn leeren(&mut self) {
        self.auswahl.clear();
        self.punkte.clear();
        self.zug = None;
    }
}

impl ElektroCadApp {
    /// Ebene an- oder ausschalten.
    pub(crate) fn fb_schalten(&mut self, an: bool) {
        self.fb_zug_abbrechen();
        self.fb.leeren();
        self.fb.an = an;
        self.fb.werkzeug = FbWerkzeug::Auswahl;
        if an {
            self.abbrechen();
            self.auswahl = None;
            self.eigenschaften_offen = true;
        }
    }

    /// Text so, wie er auf dem Blatt steht. Leere Variablen bleiben als
    /// "{name}" stehen, sonst könnte man sie nicht anklicken.
    pub(crate) fn fb_anzeige<'a>(&'a self, kontext: &'a Kontext) -> impl Fn(&str) -> String + 'a {
        move |t| {
            let s = ersetzen(t, kontext, &self.projekt.variablen);
            if s.trim().is_empty() { t.into() } else { s }
        }
    }

    /// Formblatt ändern, mit Rückgängig-Schritt. Gibt das Ergebnis von `f` zurück.
    pub(crate) fn fb_aendern<R>(&mut self, f: impl FnOnce(&mut Formblatt) -> R) -> Option<R> {
        self.verlauf.merken(&self.projekt);
        self.geaendert = true;
        self.projekt.formblatt_mut(self.blatt).ok().map(f)
    }

    /// Neues Element anlegen und markieren.
    pub(crate) fn fb_neu(&mut self, e: FormElement) {
        if !fe::hat_groesse(&e.form) {
            return;
        }
        let nr = self.fb_aendern(|f| {
            f.elemente.push(e);
            f.elemente.len() - 1
        });
        self.fb.auswahl = nr.into_iter().collect();
    }

    /// Text setzen; danach steht der Cursor rechts im Textfeld.
    pub(crate) fn fb_text_setzen(&mut self, p: Punkt) {
        self.fb_neu(FormElement::text(p, "Text", 2.8, Ausrichtung::Links));
        self.fb.werkzeug = FbWerkzeug::Auswahl;
        self.fb.text_fokus = true;
        self.eigenschaften_offen = true;
    }

    /// Geladenes Bild mit der linken oberen Ecke bei `p` setzen (40 mm breit,
    /// hohe Bilder 20 mm hoch).
    pub(crate) fn fb_bild_setzen(&mut self, p: Punkt) {
        let Some((name, bild)) = self.fb.bild_wahl.take() else {
            return;
        };
        let (b, h) = (bild.breite.max(1) as f64, bild.hoehe.max(1) as f64);
        let faktor = (40.0 / b).min(20.0 / h);
        let ecke = p + Punkt::mm_f(b * faktor, h * faktor);
        let nr = self.fb_aendern(|f| {
            let bild = f.bild_aufnehmen(&name, bild);
            f.elemente.push(FormElement {
                bild: Some(bild),
                ..FormElement::neu(Form::Rechteck { a: p, b: ecke })
            });
            f.elemente.len() - 1
        });
        self.fb.auswahl = nr.into_iter().collect();
        self.fb.werkzeug = FbWerkzeug::Auswahl;
    }

    pub(crate) fn fb_loeschen(&mut self) {
        if !self.fb.auswahl.is_empty() {
            let a = std::mem::take(&mut self.fb.auswahl);
            self.fb_aendern(|f| fe::loeschen(f, &a));
        }
    }

    pub(crate) fn fb_kopieren(&mut self) -> bool {
        if self.fb.auswahl.is_empty() {
            return false;
        }
        let f = self.projekt.formblatt_oder_rahmen(self.blatt);
        self.fb.ablage = fe::kopieren(&f, &self.fb.auswahl);
        true
    }

    /// Ablage einfügen, 5 mm versetzt. Auch auf ein anderes Blatt.
    pub(crate) fn fb_einfuegen(&mut self) {
        if self.fb.ablage.elemente.is_empty() {
            return;
        }
        let delta = Punkt::mm(5, 5);
        let ablage = std::mem::take(&mut self.fb.ablage);
        if let Some(neu) = self.fb_aendern(|f| fe::einfuegen(f, &ablage, delta)) {
            // Nochmal einfügen landet weiter versetzt
            let f = self.projekt.formblatt_oder_rahmen(self.blatt);
            self.fb.ablage = fe::kopieren(&f, &neu);
            self.fb.auswahl = neu;
        }
    }

    pub(crate) fn fb_reihenfolge(&mut self, vorn: bool) {
        let a = std::mem::take(&mut self.fb.auswahl);
        if let Some(neu) = self.fb_aendern(|f| fe::reihenfolge(f, &a, vorn)) {
            self.fb.auswahl = neu;
        }
    }

    /// Laufendes Ziehen zurücknehmen. `true`, wenn etwas lief.
    pub(crate) fn fb_zug_abbrechen(&mut self) -> bool {
        match self.fb.zug.take() {
            Some(Zug::Schieben(_, _, vorher) | Zug::Griff(_, _, vorher)) => {
                self.projekt = *vorher;
                true
            }
            z => z.is_some(),
        }
    }

    /// Tasten, solange die Ebene an ist.
    pub(crate) fn fb_tasten(&mut self, ctx: &egui::Context) {
        use egui::Key;
        let (strg, shift) = ctx.input(|i| (i.modifiers.command, i.modifiers.shift));
        let taste = |k| ctx.input(|i| i.key_pressed(k));
        // Kopieren/Ausschneiden/Einfügen kommen bei egui als eigene Ereignisse
        let hat = |f: fn(&egui::Event) -> bool| ctx.input(|i| i.events.iter().any(f));
        if taste(Key::Escape) {
            self.fb_abbrechen();
        }
        // Beim Ziehen keine anderen Befehle: die Nummern der Teile müssen stimmen
        if self.fb.zug.is_some() {
            return;
        }
        if taste(Key::Delete) || taste(Key::Backspace) {
            self.fb_loeschen();
        }
        if strg && taste(Key::Z) {
            self.rueckgaengig(shift);
        }
        if strg && taste(Key::Y) {
            self.rueckgaengig(true);
        }
        if strg && taste(Key::A) {
            let f = self.projekt.formblatt_oder_rahmen(self.blatt);
            self.fb.auswahl = (0..f.elemente.len()).collect();
            self.fb.werkzeug = FbWerkzeug::Auswahl;
        }
        if hat(|e| matches!(e, egui::Event::Copy)) {
            self.fb_kopieren();
        }
        if hat(|e| matches!(e, egui::Event::Cut)) && self.fb_kopieren() {
            self.fb_loeschen();
        }
        if hat(|e| matches!(e, egui::Event::Paste(_))) || (strg && taste(Key::V)) {
            self.fb_einfuegen();
        }
        if strg && taste(Key::D) && self.fb_kopieren() {
            self.fb_einfuegen();
        }
        // Pfeiltasten: einen Fang-Schritt
        let schritt = |plus, minus| i64::from(taste(plus)) - i64::from(taste(minus));
        let (dx, dy) = (
            schritt(Key::ArrowRight, Key::ArrowLeft),
            schritt(Key::ArrowDown, Key::ArrowUp),
        );
        if (dx, dy) != (0, 0) && !self.fb.auswahl.is_empty() {
            let r = self.fb.fang.0.0;
            let a = self.fb.auswahl.clone();
            self.fb_aendern(|f| fe::verschieben(f, &a, Punkt::neu(Laenge(dx * r), Laenge(dy * r))));
        }
    }

    /// Esc: Schritt für Schritt zurück. Ziehen, Bogen, Werkzeug, Auswahl.
    fn fb_abbrechen(&mut self) {
        if self.fb_zug_abbrechen() {
        } else if !self.fb.punkte.is_empty() {
            self.fb.punkte.clear();
        } else if self.fb.werkzeug != FbWerkzeug::Auswahl {
            self.fb.werkzeug = FbWerkzeug::Auswahl;
            self.fb.bild_wahl = None;
        } else {
            self.fb.auswahl.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> ElektroCadApp {
        let mut app = ElektroCadApp::neu();
        app.fb_schalten(true);
        app
    }

    #[test]
    fn nur_ansehen_aendert_nichts() {
        let mut app = app();
        app.fb.auswahl = vec![0, 1];
        assert!(app.fb_kopieren());
        app.fb_schalten(false);
        assert!(app.projekt.formblatt.is_none() && !app.datei.ungespeichert);
    }

    #[test]
    fn zeichnen_gilt_fuer_alle_und_geht_zurueck() {
        let mut app = app();
        let alt = app.projekt.clone();
        let anzahl = alt.formblatt_oder_rahmen(app.blatt).elemente.len();
        app.fb_text_setzen(Punkt::mm(50, 50));
        assert_eq!(app.fb.auswahl, [anzahl]);
        // Alle Blätter ohne eigene Vorlage zeigen den neuen Text
        for b in &app.projekt.blaetter {
            let n = app.projekt.formblatt_von(b.id).map(|f| f.elemente.len());
            assert_eq!(n, b.vorlage.is_none().then_some(anzahl + 1));
        }
        // Kopie, dann beides löschen
        assert!(app.fb_kopieren());
        app.fb_einfuegen();
        app.fb.auswahl = vec![anzahl, anzahl + 1];
        app.fb_loeschen();
        for _ in 0..3 {
            app.rueckgaengig(false);
        }
        assert_eq!(app.projekt, alt);
        assert!(app.fb.auswahl.is_empty());
    }

    #[test]
    fn leere_form_wird_nicht_angelegt() {
        let mut app = app();
        app.fb_neu(FormElement::neu(Form::rechteck_mm((1.0, 1.0), (1.0, 9.0))));
        assert!(app.projekt.formblatt.is_none() && !app.verlauf.kann_zurueck());
    }

    #[test]
    fn leere_variable_bleibt_sichtbar() {
        let mut app = app();
        app.projekt.schriftfeld.firma.clear();
        app.projekt.schriftfeld.abteilung = "Instandhaltung".into();
        let k = app.kontext();
        let a = app.fb_anzeige(&k);
        assert_eq!(a("{firma}"), "{firma}");
        assert_eq!(a("Abt. {abteilung}"), "Abt. Instandhaltung");
    }
}
