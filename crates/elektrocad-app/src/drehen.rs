//! Markiertes Bauteil drehen und spiegeln (Tasten R, H, V, Knöpfe, Rechtsklick).

use super::*;

/// Was soll mit dem Bauteil passieren?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Bewegung {
    /// 90° gegen den Uhrzeigersinn
    Drehen,
    /// Links und rechts tauschen
    Seitlich,
    /// Oben und unten tauschen
    Hoch,
}

/// Taste, Knopf und Erklärung.
const KNOEPFE: [(Bewegung, egui::Key, &str, &str); 3] = [
    (
        Bewegung::Drehen,
        egui::Key::R,
        "Drehen (R)",
        "90° gegen den Uhrzeigersinn",
    ),
    (
        Bewegung::Seitlich,
        egui::Key::H,
        "↔ Spiegeln (H)",
        "Links und rechts tauschen. Norm: Kontakte schalten von links nach rechts.",
    ),
    (
        Bewegung::Hoch,
        egui::Key::V,
        "↕ Spiegeln (V)",
        "Oben und unten tauschen",
    ),
];

/// Knöpfe zeigen. Ergebnis: der geklickte.
pub(crate) fn knoepfe(ui: &mut egui::Ui) -> Option<Bewegung> {
    let mut wahl = None;
    for (b, _, text, tipp) in KNOEPFE {
        if ui.button(text).on_hover_text(tipp).clicked() {
            wahl = Some(b);
        }
    }
    wahl
}

/// Taste gedrückt? (ohne Strg, Umschalt und Alt)
pub(crate) fn taste(ctx: &egui::Context) -> Option<Bewegung> {
    let gedrueckt = |k| ctx.input(|i| i.key_pressed(k) && i.modifiers.is_none());
    let treffer = KNOEPFE.iter().find(|(_, k, _, _)| gedrueckt(*k));
    treffer.map(|(b, _, _, _)| *b)
}

impl ElektroCadApp {
    /// Markiertes Bauteil drehen oder spiegeln. Hängen Leitungen daran, steht unten,
    /// ob Anschlüsse getauscht haben oder warum es nicht geht.
    pub(crate) fn auswahl_bewegen(&mut self, b: Bewegung) {
        let Some(Treffer::Bauteil(id)) = self.auswahl else {
            return;
        };
        let vorher = self.projekt.clone();
        let p = &mut self.projekt;
        let ergebnis = match b {
            Bewegung::Drehen => p.bauteil_drehen(id),
            Bewegung::Seitlich => p.bauteil_spiegeln(id, true),
            Bewegung::Hoch => p.bauteil_spiegeln(id, false),
        };
        self.datei.meldung = match ergebnis {
            Ok(getauscht) => {
                self.verlauf.merken(&vorher);
                self.geaendert = true;
                (!getauscht.is_empty()).then(|| {
                    let paare = ecad_core::getauscht_text(&getauscht);
                    format!("Anschlüsse getauscht ({paare}): Leitungen prüfen.")
                })
            }
            Err(e) => Some(format!("{e}.")),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meldung_wenn_anschluesse_tauschen() {
        let mut app = ElektroCadApp::neu();
        let b = app.projekt.blatt_anlegen("Test");
        app.blatt_wechseln(b);
        let lage = ecad_core::Lage::bei(Punkt::mm(50, 50));
        let id = app
            .projekt
            .bauteil_setzen(b, "schliesser", "-K9", lage)
            .unwrap();
        app.auswahl = Some(Treffer::Bauteil(id));
        // Ohne Leitung: nichts zu melden
        app.auswahl_bewegen(Bewegung::Hoch);
        assert_eq!(app.datei.meldung, None);
        let lage = app.projekt.bauteil_nach_id(id).unwrap().lage;
        assert!(lage.gespiegelt);
        app.projekt
            .leitung_ziehen(b, &[Punkt::mm(50, 20), Punkt::mm(50, 45)])
            .unwrap();
        app.auswahl_bewegen(Bewegung::Seitlich);
        assert_eq!(app.datei.meldung, None);
        app.auswahl_bewegen(Bewegung::Hoch);
        let m = app.datei.meldung.clone().unwrap();
        assert!(m.contains("getauscht") && m.contains('/'), "{m}");
        // Jede Bewegung ist ein Schritt
        app.rueckgaengig(false);
        app.rueckgaengig(false);
        app.rueckgaengig(false);
        let lage = app.projekt.bauteil_nach_id(id).unwrap().lage;
        assert!(!lage.gespiegelt);
    }
}
