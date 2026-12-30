//! Passendes Symbol für einen Katalog-Artikel vorschlagen.
//!
//! Vorsichtige Regel: lieber kein Symbol als ein falsches.
//! 1. Hat der Artikel eine ETIM-Klasse, zählt nur sie.
//! 2. Sonst zählt das erste Wort der Bezeichnung. "Hilfsschalter für Schütz"
//!    bekommt deshalb kein Schütz-Symbol.
//!
//! Der Vorschlag ist eine Hilfe. Im Fenster "Bauteile" ist er änderbar.

/// Vorschlag: Symbolname ("" = keins) und Kennbuchstabe ("" = unbekannt).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Vorschlag {
    pub symbol: &'static str,
    pub kennbuchstabe: &'static str,
}

/// Geräteart, soweit wir sie unterscheiden.
#[derive(Clone, Copy)]
enum Geraet {
    Schuetz,
    Zeitrelais,
    Leitungsschutz,
    Fehlerstrom,
    Motorschutz,
    Ueberlast,
    Lasttrenner,
    Klemme,
    Netzteil,
    Taster,
    Meldeleuchte,
    NotHalt,
    Motor,
    Umrichter,
    Naeherung,
    Magnetventil,
}

/// ETIM-Klassen (geprüft am 2026-12-22 mit viewer.etim-international.com).
const KLASSEN: [(&str, Geraet); 11] = [
    ("EC000066", Geraet::Schuetz),        // Leistungsschütz
    ("EC000196", Geraet::Schuetz),        // Hilfsschütz
    ("EC001437", Geraet::Schuetz),        // Schaltrelais
    ("EC001439", Geraet::Zeitrelais),     // Zeitrelais
    ("EC000042", Geraet::Leitungsschutz), // Leitungsschutzschalter
    ("EC000003", Geraet::Fehlerstrom),    // Fehlerstromschutzschalter
    ("EC000074", Geraet::Motorschutz),    // Motorschutzschalter
    ("EC000106", Geraet::Ueberlast),      // Thermisches Überlastrelais
    ("EC000216", Geraet::Lasttrenner),    // Lasttrennschalter
    ("EC000897", Geraet::Klemme),         // Durchgangs-Reihenklemme
    ("EC002540", Geraet::Netzteil),       // Gleichstromversorgung
];

/// Erstes Wort der Bezeichnung (klein geschrieben, ohne Striche).
const WOERTER: [(&str, Geraet); 33] = [
    ("schütz", Geraet::Schuetz),
    ("leistungsschütz", Geraet::Schuetz),
    ("hilfsschütz", Geraet::Schuetz),
    ("installationsschütz", Geraet::Schuetz),
    ("zeitrelais", Geraet::Zeitrelais),
    ("leitungsschutzschalter", Geraet::Leitungsschutz),
    ("lsschalter", Geraet::Leitungsschutz),
    ("fehlerstromschutzschalter", Geraet::Fehlerstrom),
    ("fischutzschalter", Geraet::Fehlerstrom),
    ("fischalter", Geraet::Fehlerstrom),
    ("motorschutzschalter", Geraet::Motorschutz),
    ("überlastrelais", Geraet::Ueberlast),
    ("motorschutzrelais", Geraet::Ueberlast),
    ("lasttrennschalter", Geraet::Lasttrenner),
    ("hauptschalter", Geraet::Lasttrenner),
    ("durchgangsklemme", Geraet::Klemme),
    ("durchgangsreihenklemme", Geraet::Klemme),
    ("netzteil", Geraet::Netzteil),
    ("schaltnetzteil", Geraet::Netzteil),
    ("stromversorgung", Geraet::Netzteil),
    ("drucktaster", Geraet::Taster),
    ("taster", Geraet::Taster),
    ("leuchtmelder", Geraet::Meldeleuchte),
    ("meldeleuchte", Geraet::Meldeleuchte),
    ("nothalt", Geraet::NotHalt),
    ("nothalttaster", Geraet::NotHalt),
    ("notaustaster", Geraet::NotHalt),
    ("drehstrommotor", Geraet::Motor),
    ("drehstromasynchronmotor", Geraet::Motor),
    ("asynchronmotor", Geraet::Motor),
    ("frequenzumrichter", Geraet::Umrichter),
    ("näherungsschalter", Geraet::Naeherung),
    ("magnetventil", Geraet::Magnetventil),
];

/// Vorschlag aus ETIM-Klasse, Bezeichnung und (falls bekannt) Polzahl.
pub fn vorschlag(klasse: &str, bezeichnung: &str, polzahl: Option<&str>) -> Vorschlag {
    let text = bezeichnung.to_lowercase();
    let geraet = if klasse.starts_with("EC") {
        KLASSEN.iter().find(|k| k.0 == klasse).map(|k| k.1)
    } else {
        let wort: String = text
            .split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':' | '('))
            .find(|w| !w.is_empty())
            .unwrap_or_default()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect();
        WOERTER.iter().find(|w| w.0 == wort).map(|w| w.1)
    };
    let Some(geraet) = geraet else {
        return Vorschlag::default();
    };
    let pole = polzahl
        .and_then(|p| p.trim().parse().ok())
        .or_else(|| pole_aus_text(&text));
    let (symbol, kennbuchstabe) = match geraet {
        Geraet::Schuetz => ("spule", "K"),
        Geraet::Zeitrelais => ("zeitrelais", "K"),
        // Ohne Polzahl kein Vorschlag
        Geraet::Leitungsschutz => match pole {
            Some(1) => ("ls_1polig", "F"),
            Some(2) => ("ls_2polig", "F"),
            Some(3) => ("ls_3polig", "F"),
            Some(4) => ("ls_4polig", "F"),
            _ => ("", "F"),
        },
        Geraet::Fehlerstrom => match pole {
            Some(2) => ("fi_2polig", "F"),
            Some(4) => ("fi_4polig", "F"),
            _ => ("", "F"),
        },
        Geraet::Motorschutz => ("motorschutz", "Q"),
        Geraet::Ueberlast => ("ueberlastrelais", "F"),
        Geraet::Lasttrenner if pole == Some(3) => ("hauptschalter", "Q"),
        Geraet::Lasttrenner => ("", "Q"),
        Geraet::Klemme => ("klemme", "X"),
        Geraet::Netzteil => ("netzteil", "G"),
        // Öffner oder Schließer muss eindeutig sein
        Geraet::Taster => match (text.contains("schließer"), text.contains("öffner")) {
            (true, false) => ("taster", "S"),
            (false, true) => ("taster_oeffner", "S"),
            _ => ("", "S"),
        },
        Geraet::Meldeleuchte => ("meldeleuchte", "P"),
        Geraet::NotHalt => ("not_halt", "S"),
        Geraet::Motor => ("motor", "M"),
        Geraet::Umrichter => ("frequenzumrichter", "T"),
        Geraet::Naeherung => ("naeherungsschalter", "B"),
        Geraet::Magnetventil => ("magnetventil", "M"),
    };
    Vorschlag {
        symbol,
        kennbuchstabe,
    }
}

/// Polzahl aus Text wie "3-polig", "1 polig", "3P" oder "1P+N" (= 2).
fn pole_aus_text(text: &str) -> Option<u8> {
    let zeichen: Vec<char> = text.chars().collect();
    for (i, c) in zeichen.iter().enumerate() {
        let Some(zahl) = c.to_digit(10) else { continue };
        // Nur einzelne Ziffern: "13polig" oder "2,3p" zählen nicht
        let davor = i.checked_sub(1).map(|v| zeichen[v]);
        if davor.is_some_and(|v| v.is_alphanumeric() || matches!(v, ',' | '.')) {
            continue;
        }
        let rest: String = zeichen[i + 1..].iter().take(8).collect();
        let nach = rest.trim_start_matches([' ', '-']);
        let kurz = rest
            .strip_prefix('p')
            .filter(|r| !r.starts_with(char::is_alphanumeric));
        if nach.starts_with("pol") || kurz.is_some() {
            let n = kurz.is_some_and(|r| r.starts_with("+n"))
                || nach
                    .trim_start_matches(char::is_alphabetic)
                    .starts_with("+n");
            return Some(zahl as u8 + u8::from(n));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn symbol(klasse: &str, text: &str) -> &'static str {
        vorschlag(klasse, text, None).symbol
    }

    #[test]
    fn etim_klasse_geht_vor() {
        assert_eq!(symbol("EC000066", "3RT2015-1BB41"), "spule");
        assert_eq!(symbol("EC000897", "UT 2,5"), "klemme");
        // Bekannte Klasse ohne Regel: Text zählt dann nicht
        assert_eq!(symbol("EC999999", "Schütz 3-polig"), "");
        assert_eq!(vorschlag("EC000042", "S201", Some("1")).symbol, "ls_1polig");
        assert_eq!(vorschlag("EC000042", "S203", Some("3")).symbol, "ls_3polig");
        assert_eq!(vorschlag("EC000042", "S202", Some("2")).symbol, "ls_2polig");
        assert_eq!(vorschlag("EC000042", "S204", Some("4")).symbol, "ls_4polig");
        assert_eq!(vorschlag("EC000003", "F204", Some("4")).symbol, "fi_4polig");
        // Einen dreipoligen FI kennen wir nicht: kein Symbol, aber der Buchstabe
        assert_eq!(vorschlag("EC000003", "F203", Some("3")).symbol, "");
        assert_eq!(vorschlag("EC000003", "F203", Some("3")).kennbuchstabe, "F");
    }

    #[test]
    fn text_nur_wenn_das_geraet_vorne_steht() {
        assert_eq!(symbol("", "Schütz 3-polig, 24 V DC"), "spule");
        assert_eq!(symbol("", "Hilfsschalter für Schütz"), "");
        assert_eq!(
            symbol("", "Leitungsschutzschalter B16, 1-polig"),
            "ls_1polig"
        );
        assert_eq!(symbol("", "LS-Schalter C16 3P"), "ls_3polig");
        assert_eq!(
            symbol("", "Leitungsschutzschalter B16"),
            "",
            "Polzahl fehlt"
        );
        assert_eq!(symbol("", "Leitungsschutzschalter B16 1P+N"), "ls_2polig");
        assert_eq!(symbol("", "FI-Schutzschalter 40 A, 3P+N"), "fi_4polig");
        assert_eq!(symbol("", "FI/LS-Schalter B16 1P+N"), "", "Kombi-Gerät");
        assert_eq!(symbol("", "Drucktaster grün, 1 Schließer"), "taster");
        assert_eq!(symbol("", "Drucktaster 1 Schließer 1 Öffner"), "");
        assert_eq!(symbol("", ""), "");
    }

    #[test]
    fn polzahl_lesen() {
        assert_eq!(pole_aus_text("b16, 3-polig"), Some(3));
        assert_eq!(pole_aus_text("c16 1p+n"), Some(2));
        assert_eq!(pole_aus_text("b16 1polig+n"), Some(2));
        assert_eq!(pole_aus_text("13polig"), None);
        assert_eq!(pole_aus_text("4 pfosten"), None);
    }

    /// Jedes vorgeschlagene Symbol gibt es wirklich, mit gleichem Kennbuchstaben.
    #[test]
    fn symbole_gibt_es() {
        let mut p = ecad_core::Projekt::neu("Test");
        crate::symbole_hinzufuegen(&mut p);
        for s in ecad_lib::grundsymbole() {
            let _ = p.symbol_hinzufuegen(s);
        }
        let alle = KLASSEN
            .iter()
            .map(|k| (k.0, ""))
            .chain(WOERTER.iter().map(|w| ("", w.0)));
        for (klasse, wort) in alle {
            for pole in ["1", "2", "3", "4"] {
                for zusatz in ["", " schließer", " öffner"] {
                    let v = vorschlag(klasse, &format!("{wort}{zusatz}"), Some(pole));
                    assert_ne!(v.kennbuchstabe, "", "{klasse}{wort}");
                    if !v.symbol.is_empty() {
                        let s = p.symbole.get(v.symbol).expect(v.symbol);
                        assert_eq!(s.kennbuchstabe, v.kennbuchstabe, "{}", v.symbol);
                    }
                }
            }
        }
    }
}
