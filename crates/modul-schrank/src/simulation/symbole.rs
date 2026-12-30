//! Was die Simulation über einzelne Symbole weiß: wer schaltet wie, wer braucht Strom.
//! Anschlüsse stehen hier als Platz im Symbol (0 = erster), Namen darf man ändern.

use ecad_core::{Bauteil, Punkt};

/// Sicherungen und Schalter, die im Betrieb eingeschaltet sind.
pub(super) fn ist_schalter(symbol: &str) -> bool {
    let ls = matches!(
        symbol,
        "ls_1polig" | "ls_2polig" | "ls_3polig" | "ls_4polig"
    );
    let fi = matches!(symbol, "fi_2polig" | "fi_4polig");
    ls || fi || matches!(symbol, "sicherung" | "hauptschalter" | "motorschutz")
}

/// Geräte, die den Strom einfach durchlassen (Anschlüsse paarweise verbunden).
/// Der Umrichter gibt hier an, was am Netz liegt. Drehzahl und Start fehlen.
pub(super) fn leitet_immer(symbol: &str) -> bool {
    matches!(symbol, "ueberlastrelais" | "frequenzumrichter")
}

/// Eine Verbindung in einem Haus-Schalter.
pub(super) struct Stellung {
    /// Zweite Wippe des Serienschalters? Sie schaltet für sich allein.
    pub zweite: bool,
    /// Verbunden, wenn betätigt (`true`) oder in Ruhe (`false`)
    pub betaetigt: bool,
    pub paar: (usize, usize),
}

/// Geräte, deren Kontakte nicht paarweise an 1/2, 3/4 … liegen: Haus-Schalter und
/// Sensoren (leer = anderes Symbol).
///
/// ```text
///  Wechsel: L-1 | L-2     Kreuz: 1-3, 2-4 | 1-4, 2-3     Serien: L-1 und L-2 einzeln
/// ```
pub(super) fn stellungen(symbol: &str) -> Vec<Stellung> {
    let liste: &[(bool, bool, (usize, usize))] = match symbol {
        "wechselschalter_kontakt" => &[(false, false, (0, 1)), (false, true, (0, 2))],
        "kreuzschalter_kontakt" => &[
            (false, false, (0, 2)),
            (false, false, (1, 3)),
            (false, true, (0, 3)),
            (false, true, (1, 2)),
        ],
        "serienschalter_kontakt" => &[(false, true, (0, 1)), (true, true, (0, 2))],
        // Erkennt der Sensor etwas, führt der Ausgang Plus (1 -> 4)
        "naeherungsschalter" => &[(false, true, (0, 1))],
        // Bewegung: L geht an den geschalteten Ausgang "1"
        "bewegungsmelder_kontakt" => &[(false, true, (0, 2))],
        _ => &[],
    };
    let stellung = |&(zweite, betaetigt, paar): &_| Stellung {
        zweite,
        betaetigt,
        paar,
    };
    liste.iter().map(stellung).collect()
}

/// Einfache Verbraucher: Text, wenn zwischen den beiden Anschlüssen Spannung liegt.
pub(super) fn verbraucher(symbol: &str) -> Option<(&'static str, [usize; 2])> {
    Some(match symbol {
        "lampe" | "meldeleuchte" | "hupe" | "led" | "leuchte_3polig" => ("an", [0, 1]),
        "magnetventil" => ("an", [0, 1]),
        "klingel_2polig" => ("klingelt", [0, 1]),
        "steckdose_3polig" => ("hat Spannung", [0, 1]),
        "herd_5polig" => ("an", [0, 3]),
        // Drehstrom ohne N: Spannung zwischen zwei Außenleitern
        "durchlauferhitzer_4polig" => ("an", [0, 1]),
        _ => return None,
    })
}

/// Name der zweiten Wippe: ein eigenes Gerät in der Liste.
pub(super) fn zweite_wippe(kennzeichen: &str) -> String {
    format!("{kennzeichen} (2)")
}

/// Welches Gerät ein Klick auf dieses Teil bedient. Der Serienschalter hat zwei
/// Wippen: linke Hälfte = erste, rechte Hälfte = zweite.
pub fn geraet_bei(teil: &Bauteil, klick: Punkt) -> String {
    let abstand = |x: i64| {
        let p = teil.lage.anwenden(Punkt::mm(x, 0));
        let (dx, dy) = (klick.x - p.x, klick.y - p.y);
        dx.als_mm().hypot(dy.als_mm())
    };
    if teil.symbol.starts_with("serienschalter") && abstand(1) < abstand(-1) {
        zweite_wippe(&teil.kennzeichen)
    } else {
        teil.kennzeichen.clone()
    }
}
