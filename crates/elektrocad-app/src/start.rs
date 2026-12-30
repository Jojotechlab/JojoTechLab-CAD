//! Start-Einstellungen aus Umgebungsvariablen (für Tests und Screenshots)
//! und das Programm-Symbol.

use ecad_core::{Laenge, Punkt};
use ecad_editor::Ansicht;

/// Start-Ansicht aus Text "x_mm,y_mm,pixel_pro_mm" lesen.
pub(crate) fn start_ansicht(text: &str) -> Option<Ansicht> {
    let werte: Vec<f64> = text
        .split(',')
        .map(|t| t.trim().parse().ok())
        .collect::<Option<_>>()?;
    let [x, y, massstab] = werte[..] else {
        return None;
    };
    Some(Ansicht {
        mitte: Punkt::neu(Laenge::mm_f(x), Laenge::mm_f(y)),
        massstab,
    })
}

/// Zwei Zahlen "a,b" lesen.
pub(crate) fn zwei_zahlen(text: &str) -> Option<(f64, f64)> {
    let (a, b) = text.split_once(',')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

/// Fenstergröße, änderbar mit ELEKTROCAD_FENSTER="breite,hoehe".
pub(crate) fn fenster_groesse() -> [f32; 2] {
    std::env::var("ELEKTROCAD_FENSTER")
        .ok()
        .and_then(|t| {
            let (b, h) = t.split_once(',')?;
            Some([b.trim().parse().ok()?, h.trim().parse().ok()?])
        })
        .unwrap_or([1200.0, 800.0])
}

/// Programm-Symbol für Titelleiste und Taskleiste.
pub(crate) fn programm_icon() -> eframe::egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../icon/icon.png")).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programm_icon_laesst_sich_laden() {
        assert_eq!(programm_icon().width, 256);
    }

    #[test]
    fn start_ansicht_lesen() {
        let a = start_ansicht("320, 265.5, 8").unwrap();
        assert_eq!(a.mitte, Punkt::neu(Laenge::mm(320), Laenge::mm_f(265.5)));
        assert_eq!(a.massstab, 8.0);
        assert!(start_ansicht("1,2").is_none());
        assert!(start_ansicht("a,b,c").is_none());
    }
}
