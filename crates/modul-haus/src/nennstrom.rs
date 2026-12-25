//! Nennstrom aus dem Text eines Schutzorgans lesen (sicherheitsrelevant).
//!
//! | Text | Ergebnis | Regel |
//! |---|---|---|
//! | "B16", "3xB32", "RCBO 30mA B16" | 16, 32, 16 | 1. Zahl nach B, C oder D |
//! | "3x63A NH", "RCD 40 A" | 63, 40 | 2. Zahl mit Einheit A |
//! | "K10", "gG 35" | 10, 35 | 3. Zahl nach K, Z oder gG |
//! | "3x16" | 16 | 4. genau eine Zahl bleibt übrig |
//! | "LS1 F2" | nicht lesbar | sonst: von Hand prüfen, nicht raten |
//!
//! Stehen mehrere passende Werte da, gilt der größte (vorsichtig).

/// Eine Zahl im Text und was davor und dahinter steht.
struct Zahl {
    /// Aufgerundet auf ganze Ampere
    wert: u32,
    /// Buchstaben direkt davor, groß geschrieben (Leerzeichen erlaubt)
    davor: String,
    /// Buchstaben direkt dahinter, wie geschrieben (Leerzeichen erlaubt)
    danach: String,
    /// Steht die Zahl hinter "/" (z. B. "C16/0,03")?
    nach_schraegstrich: bool,
    /// Beginnt mit 0, z. B. Baugröße "NH00" oder "D02"
    fuehrende_null: bool,
}

/// Text in Zahlen mit ihrer Umgebung zerlegen.
fn zahlen(text: &str) -> Vec<Zahl> {
    let z: Vec<char> = text.chars().collect();
    let mut liste = Vec::new();
    let mut i = 0;
    while i < z.len() {
        if !z[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let anfang = i;
        while i < z.len()
            && (z[i].is_ascii_digit()
                || (matches!(z[i], ',' | '.') && z.get(i + 1).is_some_and(char::is_ascii_digit)))
        {
            i += 1;
        }
        let roh: String = z[anfang..i].iter().collect();
        let Ok(wert) = roh.replace(',', ".").parse::<f64>() else {
            continue;
        };
        let mut davor: Vec<char> = z[..anfang]
            .iter()
            .rev()
            .skip_while(|c| c.is_whitespace())
            .take_while(|c| c.is_alphabetic())
            .flat_map(|c| c.to_uppercase())
            .collect();
        davor.reverse();
        liste.push(Zahl {
            wert: wert.ceil() as u32,
            davor: davor.into_iter().collect(),
            danach: z[i..]
                .iter()
                .skip_while(|c| c.is_whitespace())
                .take_while(|c| c.is_alphabetic() || **c == '×')
                .collect(),
            nach_schraegstrich: z[..anfang].iter().rev().find(|c| !c.is_whitespace()) == Some(&'/'),
            fuehrende_null: roh.len() > 1 && roh.starts_with('0'),
        });
    }
    liste
}

/// Nennstrom in Ampere, `None` = nicht sicher lesbar.
pub fn nennstrom(schutz: &str) -> Option<u32> {
    let alle: Vec<Zahl> = zahlen(schutz)
        .into_iter()
        .filter(|z| {
            // Fehlerstrom (30mA), Schaltvermögen (6kA), Spannung (400V), Polzahl (3p)
            let einheit = z.danach.to_lowercase();
            let andere = ["ma", "ka", "v", "p", "pol", "polig"].contains(&einheit.as_str());
            // Anzahl: "3xB32", "3×16", "3 x 63A"
            let anzahl = einheit.starts_with('x') || einheit.starts_with('×');
            z.wert > 0 && !andere && !anzahl && !z.fuehrende_null
        })
        .collect();
    let groesste =
        |passt: &dyn Fn(&Zahl) -> bool| alle.iter().filter(|z| passt(z)).map(|z| z.wert).max();
    // "3xB32": vor der Zahl steht "XB"
    let nach = |z: &Zahl, buchstaben: &[&str]| {
        let d = z.davor.strip_prefix('X').unwrap_or(&z.davor);
        buchstaben.contains(&d)
    };
    groesste(&|z| nach(z, &["B", "C", "D"]))
        .or_else(|| groesste(&|z| z.danach == "A"))
        .or_else(|| groesste(&|z| nach(z, &["K", "Z", "GG"])))
        .or_else(|| {
            let mut rest = alle.iter().filter(|z| !z.nach_schraegstrich);
            match (rest.next(), rest.next()) {
                (Some(z), None) => Some(z.wert),
                _ => None,
            }
        })
}

#[cfg(test)]
mod tests {
    use super::nennstrom;

    #[test]
    fn uebliche_schreibweisen() {
        for (text, soll) in [
            ("B16", 16),
            ("b16", 16),
            ("C 20 A", 20),
            ("B 16 A", 16),
            ("16", 16),
            ("16A", 16),
            ("C16/0,03", 16),
            ("B16 3p", 16),
            ("3p B16", 16),
            ("K10", 10),
            ("gG 35", 35),
        ] {
            assert_eq!(nennstrom(text), Some(soll), "{text}");
        }
    }

    #[test]
    fn anzahl_name_und_fehlerstrom_sind_kein_nennstrom() {
        for (text, soll) in [
            ("3xB32", 32),
            ("3 x B32", 32),
            ("3×B32", 32),
            ("3B32", 32),
            ("LS1 B16", 16),
            ("RCBO 30mA B16", 16),
            ("RCBO B16/30mA", 16),
            ("RCD Typ B 30mA 40A", 40),
            ("6kA B16", 16),
            ("3x63A NH", 63),
            ("NH00 63A", 63),
            ("D02 35A", 35),
            ("3x16", 16),
            ("B 3x16", 16),
        ] {
            assert_eq!(nennstrom(text), Some(soll), "{text}");
        }
    }

    #[test]
    fn unklar_wird_nicht_geraten() {
        for text in ["", "RCD", "LS1 F2", "30mA", "D02"] {
            assert_eq!(nennstrom(text), None, "{text}");
        }
        // Mehrere Werte: der größte zählt (vorsichtig)
        assert_eq!(nennstrom("B16 + B20"), Some(20));
    }
}
