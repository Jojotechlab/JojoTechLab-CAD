//! Pins am Linienende setzen.
//!
//! Pins liegen immer im gewählten Pin-Raster (Standard 2,5 mm). Endet eine Linie zwischen zwei Rasterpunkten
//! (z. B. bei -8,75 mm mit Fang 1,25 mm), springt der Pin auf den nächsten
//! Rasterpunkt *nach außen* und die Linie wird bis dorthin verlängert.

use ecad_core::{Form, Laenge, Punkt, SymbolDef};

use super::pin_setzen;

/// Wert auf das Raster runden: `richtung` > 0 = aufrunden, < 0 = abrunden, 0 = nächster.
fn runden(wert: Laenge, richtung: i64, raster: Laenge) -> Laenge {
    let r = raster.0;
    let rest = wert.0.rem_euclid(r);
    if rest == 0 {
        return wert;
    }
    match richtung.signum() {
        1 => Laenge(wert.0 - rest + r),
        -1 => Laenge(wert.0 - rest),
        _ => wert.auf_raster(raster),
    }
}

/// Linienenden: (Form-Nr., Punkt-Nr., Ende, Nachbarpunkt).
fn linienenden(s: &SymbolDef) -> Vec<(usize, usize, Punkt, Punkt)> {
    let mut enden = Vec::new();
    for (i, f) in s.grafik.iter().enumerate() {
        if let Form::Linie { punkte } = f
            && punkte.len() >= 2
        {
            let n = punkte.len();
            enden.push((i, 0, punkte[0], punkte[1]));
            enden.push((i, n - 1, punkte[n - 1], punkte[n - 2]));
        }
    }
    enden
}

/// Rasterpunkt für einen Pin am Linienende `e` (Nachbarpunkt `v`): nach außen gerundet.
fn nach_aussen(e: Punkt, v: Punkt, raster: Laenge) -> Punkt {
    Punkt::neu(
        runden(e.x, e.x.0 - v.x.0, raster),
        runden(e.y, e.y.0 - v.y.0, raster),
    )
}

/// Nächstes Linienende im Umkreis `radius` um `roh`.
fn naechstes_ende(
    s: &SymbolDef,
    roh: Punkt,
    radius: Laenge,
) -> Option<(usize, usize, Punkt, Punkt)> {
    linienenden(s)
        .into_iter()
        .map(|t| {
            let d = ((t.2.x.0 - roh.x.0) as f64).hypot((t.2.y.0 - roh.y.0) as f64);
            (d, t)
        })
        .filter(|(d, _)| *d <= radius.0 as f64)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, t)| t)
}

/// Wo landet der Pin, wenn man bei `roh` (Maus ohne Raster) klickt?
/// Nahe an einem Linienende: an dessen Ende (nach außen ins Raster). Sonst nächster Rasterpunkt.
pub fn pin_ziel(s: &SymbolDef, roh: Punkt, radius: Laenge, raster: Laenge) -> Punkt {
    match naechstes_ende(s, roh, radius) {
        Some((_, _, e, v)) => nach_aussen(e, v, raster),
        None => roh.auf_raster(raster),
    }
}

/// Pin bei `roh` setzen. Am Linienende wird die Linie bis zum Pin verlängert.
/// Gibt die Pin-Nummer zurück, `None` wenn am Ziel schon ein Pin sitzt.
pub fn pin_setzen_am_ende(
    s: &mut SymbolDef,
    roh: Punkt,
    radius: Laenge,
    raster: Laenge,
) -> Option<String> {
    let ende = naechstes_ende(s, roh, radius);
    let ziel = pin_ziel(s, roh, radius, raster);
    let nummer = pin_setzen(s, ziel, raster)?;
    if let Some((form, i, _, _)) = ende
        && let Some(Form::Linie { punkte }) = s.grafik.get_mut(form)
    {
        punkte[i] = ziel;
    }
    Some(nummer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symbol_editor::{SYMBOL_RASTER, leer};

    /// Senkrechte Linie von -8,75 bis +8,75 mm (liegt NICHT im 2,5-mm-Raster).
    fn spule() -> SymbolDef {
        let mut s = leer("schütz", "K");
        s.grafik.push(Form::linie_mm(&[(0.0, -8.75), (0.0, 8.75)]));
        s
    }

    #[test]
    fn pin_springt_ans_linienende_nach_aussen() {
        let s = spule();
        let r = Laenge::mm_f(1.5);
        assert_eq!(
            pin_ziel(&s, Punkt::mm_f(0.2, -8.6), r, SYMBOL_RASTER),
            Punkt::mm(0, -10)
        );
        assert_eq!(
            pin_ziel(&s, Punkt::mm_f(0.0, 8.75), r, SYMBOL_RASTER),
            Punkt::mm(0, 10)
        );
        // Weit weg vom Ende: normales Raster
        assert_eq!(
            pin_ziel(&s, Punkt::mm_f(5.1, 0.1), r, SYMBOL_RASTER),
            Punkt::mm(5, 0)
        );
    }

    #[test]
    fn linie_wird_bis_zum_pin_verlaengert() {
        let mut s = spule();
        let r = Laenge::mm_f(1.5);
        assert_eq!(
            pin_setzen_am_ende(&mut s, Punkt::mm_f(0.0, -8.75), r, SYMBOL_RASTER),
            Some("1".into())
        );
        assert_eq!(
            pin_setzen_am_ende(&mut s, Punkt::mm_f(0.0, 8.75), r, SYMBOL_RASTER),
            Some("2".into())
        );
        assert_eq!(s.grafik[0], Form::linie_mm(&[(0.0, -10.0), (0.0, 10.0)]));
        assert_eq!(s.pins[0].position, Punkt::mm(0, -10));
        assert_eq!(s.pins[1].position, Punkt::mm(0, 10));
        // Zweites Mal an dieselbe Stelle: schon ein Pin
        assert_eq!(
            pin_setzen_am_ende(&mut s, Punkt::mm(0, 10), r, SYMBOL_RASTER),
            None
        );
    }

    #[test]
    fn ende_im_raster_bleibt_wo_es_ist() {
        let mut s = leer("t", "X");
        s.grafik.push(Form::linie_mm(&[(0.0, -7.5), (0.0, 7.5)]));
        let r = Laenge::mm_f(1.5);
        assert_eq!(
            pin_ziel(&s, Punkt::mm_f(0.3, -7.0), r, SYMBOL_RASTER),
            Punkt::mm_f(0.0, -7.5)
        );
    }
}
