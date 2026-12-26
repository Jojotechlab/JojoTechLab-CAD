//! Befehls-Katalog: alle `ecad`-Befehle, die Claude über MCP nutzen darf.
//! `befehle_finden` zeigt diesen Katalog, `befehl_ausfuehren` und `stapel`
//! prüfen jeden Aufruf dagegen.

use serde_json::{Value, json};

/// Was ein Befehl mit der Datei macht.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Art {
    /// Liest nur einen Plan.
    Lesen,
    /// Ändert einen Plan (darf in `stapel`).
    Aendern,
    /// Legt einen neuen Plan an.
    Anlegen,
    /// Liest die Bauteil-Datenbank.
    Datenbank,
    /// Braucht keine Datei.
    OhneDatei,
}

impl Art {
    fn name(self) -> &'static str {
        match self {
            Art::Lesen => "lesen",
            Art::Aendern => "ändern",
            Art::Anlegen => "anlegen",
            Art::Datenbank => "datenbank",
            Art::OhneDatei => "ohne datei",
        }
    }
}

/// Ein Befehl im Katalog.
#[derive(Debug, Clone, Copy)]
pub struct Befehl {
    pub name: &'static str,
    pub art: Art,
    /// Erlaubte Anzahl Zusatz-Angaben (min, max).
    pub angaben: (usize, usize),
    /// Kurze Beschreibung der Angaben, z. B. "[alt, neu]".
    pub angaben_text: &'static str,
    pub beschreibung: &'static str,
    /// Kennt der Befehl `--json`?
    pub json: bool,
}

const fn b(
    name: &'static str,
    art: Art,
    angaben: (usize, usize),
    angaben_text: &'static str,
    beschreibung: &'static str,
    json: bool,
) -> Befehl {
    Befehl {
        name,
        art,
        angaben,
        angaben_text,
        beschreibung,
        json,
    }
}

use Art::*;

/// Der ganze Katalog.
pub const KATALOG: &[Befehl] = &[
    b(
        "pruefen",
        Lesen,
        (0, 0),
        "[]",
        "Fehler und Warnungen im Plan (nur eine Hilfe, Elektrofachkraft prüft)",
        true,
    ),
    b(
        "info",
        Lesen,
        (0, 0),
        "[]",
        "Übersicht: Blätter, Bauteile, Leitungen",
        true,
    ),
    b("netze", Lesen, (0, 0), "[]", "Netzliste je Blatt", true),
    b(
        "klemmen",
        Lesen,
        (0, 0),
        "[]",
        "Klemmen kurz (Netze je Klemme)",
        true,
    ),
    b(
        "klemmenplan",
        Lesen,
        (0, 0),
        "[]",
        "Klemmenplan: innen/außen, Art (N, PE), Brücken",
        true,
    ),
    b(
        "kabelplan",
        Lesen,
        (0, 0),
        "[]",
        "Kabel mit Aderliste",
        true,
    ),
    b(
        "verdrahtung",
        Lesen,
        (0, 0),
        "[]",
        "Verdrahtungsliste: Nummer, Anschlüsse, mm², Farbe",
        true,
    ),
    b(
        "kontakte",
        Lesen,
        (0, 0),
        "[]",
        "Kontaktspiegel aller Spulen",
        true,
    ),
    b(
        "inhalt",
        Lesen,
        (0, 0),
        "[]",
        "Inhaltsverzeichnis: Blätter mit Geräten",
        true,
    ),
    b(
        "aufbau",
        Lesen,
        (0, 0),
        "[]",
        "Schrank-Aufbau: Platten, Schienen-Belegung",
        true,
    ),
    b(
        "querverweise",
        Lesen,
        (0, 0),
        "[]",
        "Alle Querverweise: automatisch, von Hand, weicht ab",
        true,
    ),
    b(
        "stromkreise",
        Lesen,
        (0, 0),
        "[]",
        "Verteilerplan (Hausinstallation)",
        true,
    ),
    b(
        "raeume",
        Lesen,
        (0, 0),
        "[]",
        "Räume mit Fläche und Steckdosen/Leuchten",
        true,
    ),
    b(
        "verknuepfung",
        Lesen,
        (0, 0),
        "[]",
        "Haus: Welches Gerät steht im Grundriss und im Stromlaufplan (gleiches Kennzeichen), was fehlt?",
        true,
    ),
    b(
        "stueckliste",
        Lesen,
        (0, 0),
        "[]",
        "Stückliste aller Module",
        true,
    ),
    b(
        "betriebsmittel",
        Lesen,
        (0, 0),
        "[]",
        "Geräte mit Kennzeichen (BMK) und Aufgabe",
        true,
    ),
    b(
        "bericht",
        Lesen,
        (0, 0),
        "[]",
        "Gesamtbericht als Markdown",
        false,
    ),
    b(
        "csv",
        Lesen,
        (1, 1),
        "[liste] liste = stueckliste|stromkreise|raeume|klemmen|kabel|leitungen|querverweise|aufbau|verknuepfung",
        "Liste als CSV-Text (Trennzeichen ;)",
        false,
    ),
    b(
        "umbenennen",
        Aendern,
        (2, 2),
        "[alt, neu] z. B. [\"-K1\", \"-K5\"]",
        "Kennzeichen ändern",
        false,
    ),
    b(
        "nummerieren",
        Aendern,
        (0, 0),
        "[]",
        "Geräte neu durchzählen (-K1, -K2 …) nach Blatt, Spalte, Zeile",
        false,
    ),
    b(
        "anlage-ort",
        Aendern,
        (3, 3),
        "[blatt, anlage, ort] z. B. [\"2\", \"A1\", \"S1\"], \"-\" = entfernen",
        "=Anlage +Ort vor alle Kennzeichen eines Blatts",
        false,
    ),
    b(
        "kabel-neu",
        Aendern,
        (4, 5),
        "[kabel, typ, von, nach, (länge)] z. B. [\"-W1\", \"ÖLFLEX 4G1,5\", \"-X5\", \"-M2\", \"10 m\"]",
        "Kabel anlegen",
        false,
    ),
    b(
        "kabel-loeschen",
        Aendern,
        (1, 1),
        "[kabel]",
        "Kabel entfernen",
        false,
    ),
    b(
        "anschluss-nummer",
        Aendern,
        (2, 2),
        "[anschluss, neu] z. B. [\"-K1:13\", \"23\"]",
        "Anschlussnummer nur an diesem Bauteil ändern",
        false,
    ),
    b(
        "klemme-funktion",
        Aendern,
        (2, 2),
        "[klemme, text] z. B. [\"-X1:3\", \"Motor W\"], leer = automatisch",
        "Funktion im Klemmenplan",
        false,
    ),
    b(
        "leitungen-beschriften",
        Aendern,
        (0, 0),
        "[]",
        "Leitungen ohne Nummer/Farbe beschriften",
        false,
    ),
    b(
        "stromlaufplan-auto",
        Aendern,
        (0, 0),
        "[]",
        "Haus: Was nur im Grundriss steht, auf ein neues Blatt im Stromlaufplan setzen (ohne Leitungen)",
        false,
    ),
    b(
        "aufbau-auto",
        Aendern,
        (0, 2),
        "[(breite, höhe)] in mm",
        "Schrank-Geräte auf die Hutschienen setzen",
        false,
    ),
    b(
        "querverweise-zuruecksetzen",
        Aendern,
        (0, 1),
        "[(\"alle\")]",
        "Abweichende Hand-Querverweise löschen",
        false,
    ),
    b(
        "formatieren",
        Aendern,
        (0, 0),
        "[]",
        "Datei sauber neu schreiben",
        false,
    ),
    b(
        "neu",
        Anlegen,
        (0, 0),
        "[]",
        "Beispielplan anlegen (überschreibt nichts)",
        false,
    ),
    b(
        "db-suchen",
        Datenbank,
        (0, 20),
        "[wörter …] z. B. [\"schütz\", \"24\"]",
        "Bauteile in der Datenbank suchen",
        false,
    ),
    b(
        "db-zeigen",
        Datenbank,
        (1, 1),
        "[id]",
        "Ein Bauteil ganz zeigen",
        false,
    ),
    b(
        "db-kataloge",
        Datenbank,
        (0, 0),
        "[]",
        "Importierte Hersteller-Kataloge in der Datenbank zeigen",
        false,
    ),
    b(
        "kennbuchstaben",
        OhneDatei,
        (0, 0),
        "[]",
        "Kennbuchstaben nach IEC 81346-2",
        true,
    ),
];

/// Befehl im Katalog suchen.
pub fn finden(name: &str) -> Option<&'static Befehl> {
    KATALOG.iter().find(|b| b.name == name)
}

/// Befehle als JSON-Liste, gefiltert nach Suchwort (leer = alle).
pub fn suchen(suche: &str) -> Value {
    let s = suche.trim().to_lowercase();
    let treffer: Vec<Value> = KATALOG
        .iter()
        .filter(|b| {
            s.is_empty()
                || b.name.contains(&s)
                || b.beschreibung.to_lowercase().contains(&s)
                || b.art.name().contains(&s)
        })
        .map(|b| {
            json!({
                "befehl": b.name,
                "art": b.art.name(),
                "angaben": b.angaben_text,
                "beschreibung": b.beschreibung,
                "json": b.json
            })
        })
        .collect();
    Value::Array(treffer)
}

/// Argumente für `ecad_cli::ausfuehren` bauen und prüfen.
/// `datei` ist schon aufgelöst (oder `None` bei Befehlen ohne Datei).
/// Probe-Läufe macht der Server selbst (Sicherung + zurückschreiben),
/// weil nicht jeder ecad-Befehl `--probe` kennt.
pub fn argumente(
    befehl: &Befehl,
    datei: Option<String>,
    angaben: &[String],
    json: bool,
) -> Result<Vec<String>, String> {
    let (min, max) = befehl.angaben;
    if angaben.len() < min || angaben.len() > max {
        let soll = if min == max {
            min.to_string()
        } else {
            format!("{min} bis {max}")
        };
        return Err(format!(
            "{} braucht {soll} Angaben {}, bekommen: {}",
            befehl.name,
            befehl.angaben_text,
            angaben.len()
        ));
    }
    // Angaben mit "--" würden als Schalter gelesen: ablehnen
    if let Some(s) = angaben.iter().find(|s| s.starts_with("--")) {
        return Err(format!("Angabe \"{s}\" darf nicht mit -- beginnen"));
    }
    let mut v = vec![befehl.name.to_string()];
    match (befehl.art, datei) {
        (OhneDatei, _) => {}
        (_, Some(d)) => v.push(d),
        (_, None) => return Err(format!("{}: Angabe \"datei\" fehlt", befehl.name)),
    }
    v.extend(angaben.iter().cloned());
    if json && befehl.json {
        v.push("--json".into());
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn namen_eindeutig() {
        for (i, a) in KATALOG.iter().enumerate() {
            assert!(
                KATALOG[i + 1..].iter().all(|b| b.name != a.name),
                "{}",
                a.name
            );
        }
    }

    #[test]
    fn alle_befehle_kennt_ecad() {
        // Jeder Katalog-Befehl steht auch in der ecad-Hilfe
        for b in KATALOG {
            assert!(
                ecad_cli::HILFE.contains(&format!("ecad {}", b.name)),
                "{}",
                b.name
            );
        }
    }

    #[test]
    fn suche_filtert() {
        let alle = suchen("").as_array().unwrap().len();
        assert_eq!(alle, KATALOG.len());
        let kabel = suchen("kabel");
        assert!(kabel.as_array().unwrap().len() >= 3);
        assert!(
            suchen("ändern")
                .as_array()
                .unwrap()
                .iter()
                .all(|b| b["art"] == "ändern")
        );
    }

    #[test]
    fn argumente_pruefen() {
        let u = finden("umbenennen").unwrap();
        let a = argumente(
            u,
            Some("p.json".into()),
            &["-K1".into(), "-K2".into()],
            true,
        );
        // umbenennen kennt kein --json: wird weggelassen
        assert_eq!(a.unwrap(), ["umbenennen", "p.json", "-K1", "-K2"]);
        assert!(argumente(u, Some("p".into()), &["-K1".into()], false).is_err());
        assert!(argumente(u, None, &["a".into(), "b".into()], false).is_err());
        let i = finden("info").unwrap();
        assert_eq!(
            argumente(i, Some("p".into()), &[], true).unwrap(),
            ["info", "p", "--json"]
        );
        let k = finden("kennbuchstaben").unwrap();
        assert_eq!(argumente(k, None, &[], false).unwrap(), ["kennbuchstaben"]);
        let kl = finden("kabel-loeschen").unwrap();
        assert!(argumente(kl, Some("p".into()), &["--json".into()], false).is_err());
    }
}
