//! Fehler der Bauteil-Datenbank.

use std::fmt;

/// Fehler der Datenbank.
#[derive(Debug)]
pub enum DbFehler {
    Sqlite(rusqlite::Error),
    Json(serde_json::Error),
    /// Bauteil verweist auf ein Symbol, das es nicht gibt.
    SymbolFehlt(String),
    /// Bauteil verweist auf einen Footprint, den es nicht gibt.
    FootprintFehlt(String),
    /// Pin-Pad-Zuordnung passt nicht (Meldungen).
    BelegungFalsch(String),
    /// Gleiche Artikelnummer beim gleichen Hersteller gibt es schon.
    ArtikelDoppelt(String),
    /// Symbol gehört noch zu Bauteilen (Name, Anzahl).
    SymbolBenutzt(String, usize),
    /// Katalog-Artikel ohne Hersteller oder Artikelnummer (Bezeichnung).
    ArtikelUnvollstaendig(String),
    /// Bezeichnung ist leer.
    BezeichnungLeer,
    /// Datei ist von einer neueren JojoTechLab-CAD-Version.
    ZuNeu(i64),
}

impl fmt::Display for DbFehler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DbFehler::Sqlite(e) => write!(f, "Datenbank: {e}"),
            DbFehler::Json(e) => write!(f, "Symbol-Daten kaputt: {e}"),
            DbFehler::SymbolFehlt(n) => write!(f, "Symbol \"{n}\" gibt es nicht in der Datenbank"),
            DbFehler::FootprintFehlt(n) => {
                write!(f, "Footprint \"{n}\" gibt es nicht in der Datenbank")
            }
            DbFehler::BelegungFalsch(m) => write!(f, "Pin-Pad-Zuordnung: {m}"),
            DbFehler::ArtikelDoppelt(a) => write!(f, "Artikel \"{a}\" gibt es schon"),
            DbFehler::SymbolBenutzt(s, n) => {
                write!(f, "Symbol \"{s}\" gehört noch zu {n} Bauteil(en)")
            }
            DbFehler::ArtikelUnvollstaendig(b) => {
                write!(f, "Artikel \"{b}\": Hersteller oder Artikelnummer fehlt")
            }
            DbFehler::BezeichnungLeer => write!(f, "Bezeichnung ist leer"),
            DbFehler::ZuNeu(v) => write!(f, "Datenbank ist von einer neueren Version ({v})"),
        }
    }
}

impl std::error::Error for DbFehler {}

impl From<rusqlite::Error> for DbFehler {
    fn from(e: rusqlite::Error) -> DbFehler {
        DbFehler::Sqlite(e)
    }
}

impl From<serde_json::Error> for DbFehler {
    fn from(e: serde_json::Error) -> DbFehler {
        DbFehler::Json(e)
    }
}
