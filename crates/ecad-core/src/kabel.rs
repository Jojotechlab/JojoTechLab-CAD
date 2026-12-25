//! Kabel im Schaltschrank-Plan, z. B. "-W1 ÖLFLEX 4G1,5 von -X5 nach -M2".
//!
//! Gespeichert wird nur der Kopf (Kennzeichen, Typ, von, nach, Länge).
//! Welche Ader wohin geht, rechnet `modul_schrank::kabel` jedes Mal neu aus
//! dem Plan aus. So kann die Aderliste nie veralten.

use serde::{Deserialize, Serialize};

/// Ein Kabel.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Kabel {
    /// Kennzeichen, z. B. "-W1" (eindeutig im Projekt)
    pub kennzeichen: String,
    /// Typ mit Aderzahl und Querschnitt, z. B. "ÖLFLEX CLASSIC 110 4G1,5"
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub typ: String,
    /// Gerät am Anfang, z. B. "-X5" (Klemmenleiste im Schrank)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub von: String,
    /// Gerät am Ende, z. B. "-M2" (Motor im Feld)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub nach: String,
    /// Länge als Text, z. B. "12 m"
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub laenge: String,
}

/// Aufbau aus dem Typ: Aderzahl, mit Schutzleiter (G) oder ohne (X), Querschnitt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aufbau {
    pub adern: u32,
    /// "G" im Typ = eine Ader ist grün-gelb (Schutzleiter)
    pub mit_schutzleiter: bool,
    /// z. B. "1,5"
    pub querschnitt: String,
}

impl Kabel {
    /// Aufbau aus dem Typ lesen: sucht "4G1,5", "3x2,5", "7X0,75" oder "3×1,5".
    /// `None`, wenn nichts Passendes im Typ steht.
    pub fn aufbau(&self) -> Option<Aufbau> {
        self.typ.split_whitespace().find_map(aufbau_lesen)
    }
}

fn aufbau_lesen(wort: &str) -> Option<Aufbau> {
    let zahl: String = wort.chars().take_while(|c| c.is_ascii_digit()).collect();
    let adern: u32 = zahl.parse().ok()?;
    let rest = &wort[zahl.len()..];
    let mut zeichen = rest.chars();
    let trenner = zeichen.next()?;
    let mit_schutzleiter = match trenner {
        'G' | 'g' => true,
        'X' | 'x' | '×' => false,
        _ => return None,
    };
    let querschnitt = zeichen.as_str().to_string();
    let gueltig = !querschnitt.is_empty()
        && querschnitt
            .chars()
            .all(|c| c.is_ascii_digit() || c == ',' || c == '.');
    if !gueltig || adern == 0 {
        return None;
    }
    Some(Aufbau {
        adern,
        mit_schutzleiter,
        querschnitt,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typ(t: &str) -> Option<Aufbau> {
        Kabel {
            typ: t.into(),
            ..Kabel::default()
        }
        .aufbau()
    }

    #[test]
    fn aufbau_aus_typ() {
        let a = typ("ÖLFLEX CLASSIC 110 4G1,5").unwrap();
        assert_eq!((a.adern, a.mit_schutzleiter), (4, true));
        assert_eq!(a.querschnitt, "1,5");
        let a = typ("LiYY 7x0,25").unwrap();
        assert_eq!((a.adern, a.mit_schutzleiter), (7, false));
        assert_eq!(typ("NYM-J 3×1,5").unwrap().adern, 3);
        assert!(typ("irgendein Kabel").is_none());
        assert!(typ("").is_none());
        assert!(typ("4G").is_none());
    }
}
