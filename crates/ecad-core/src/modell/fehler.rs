//! Fehler beim Ändern und Prüfen des Projekts.

use std::fmt;

use super::Id;

/// Fehler beim Ändern des Modells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fehler {
    BlattUnbekannt(Id),
    /// Das letzte Blatt lässt sich nicht löschen.
    LetztesBlatt,
    SymbolUnbekannt(String),
    SymbolDoppelt(String),
    KennzeichenDoppelt(String),
    LeitungZuKurz,
    /// Eine Id kommt mehrfach vor (z. B. in einer von Hand geänderten Datei).
    IdDoppelt(Id),
    /// Eine Id ist nicht kleiner als `naechste_id`.
    IdZuGross(Id),
    /// Schlüssel in der Symbol-Sammlung passt nicht zum Symbolnamen.
    SymbolnameFalsch(String),
    /// Potenzial mit diesem Namen gibt es nicht.
    PotenzialUnbekannt(String),
    /// Potenzial mit diesem Namen gibt es schon.
    PotenzialDoppelt(String),
    /// Schiene gibt es (auf diesem Blatt) nicht.
    SchieneUnbekannt(Id),
    /// Bauteil gibt es nicht.
    BauteilUnbekannt(Id),
    /// Gerät mit diesem Kennzeichen gibt es nicht.
    GeraetUnbekannt(String),
    /// Klemme oder Unterbrechungspunkt: hat keinen Wert.
    OhneWert(String),
    /// Leitung gibt es (auf diesem Blatt) nicht.
    LeitungUnbekannt(Id),
    /// Beim Drehen oder Spiegeln dieses Bauteils entstünde eine falsche Verbindung.
    LeitungImWeg(String),
    /// Kennzeichen ist leer.
    KennzeichenLeer,
    /// Stromkreis mit diesem Namen gibt es nicht.
    StromkreisUnbekannt(String),
    /// Stromkreis mit diesem Namen gibt es schon.
    StromkreisDoppelt(String),
    /// Name des Stromkreises ist leer.
    StromkreisLeer,
    /// Raum gibt es (auf diesem Blatt) nicht.
    RaumUnbekannt(Id),
    /// Text gibt es nicht.
    TextUnbekannt(Id),
    /// Text ist leer.
    TextLeer,
    /// Anschlussnummer ist leer.
    AnschlussLeer,
    /// Anschlussnummer gibt es an diesem Gerät schon.
    AnschlussDoppelt(String),
    /// Symbol hat dieselbe Pin-Nummer mehrfach.
    PinDoppelt {
        symbol: String,
        pin: String,
    },
    /// Mit dem neuen Symbol wäre der Plan widersprüchlich (nicht mehr ladbar) oder
    /// anders verbunden.
    SymbolPasstNicht {
        symbol: String,
        grund: String,
    },
}

impl fmt::Display for Fehler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fehler::BlattUnbekannt(id) => write!(f, "Blatt {id} gibt es nicht"),
            Fehler::LetztesBlatt => {
                write!(
                    f,
                    "Das letzte Blatt bleibt, ein Plan braucht mindestens eins"
                )
            }
            Fehler::SymbolUnbekannt(n) => write!(f, "Symbol \"{n}\" gibt es nicht"),
            Fehler::SymbolDoppelt(n) => write!(f, "Symbol \"{n}\" gibt es schon"),
            Fehler::KennzeichenDoppelt(k) => write!(f, "Kennzeichen \"{k}\" ist schon vergeben"),
            Fehler::LeitungZuKurz => write!(f, "Leitung braucht mindestens 2 verschiedene Punkte"),
            Fehler::IdDoppelt(id) => write!(f, "Id {id} kommt mehrfach vor"),
            Fehler::IdZuGross(id) => write!(f, "Id {id} ist größer als erlaubt (naechste_id)"),
            Fehler::SymbolnameFalsch(n) => {
                write!(f, "Symbol unter \"{n}\" hat einen anderen Namen")
            }
            Fehler::PotenzialUnbekannt(n) => write!(f, "Potenzial \"{n}\" gibt es nicht"),
            Fehler::PotenzialDoppelt(n) => write!(f, "Potenzial \"{n}\" gibt es schon"),
            Fehler::SchieneUnbekannt(id) => write!(f, "Schiene {id} gibt es nicht"),
            Fehler::BauteilUnbekannt(id) => write!(f, "Bauteil {id} gibt es nicht"),
            Fehler::GeraetUnbekannt(k) => write!(f, "Bauteil {k} gibt es nicht"),
            Fehler::OhneWert(k) => write!(f, "{k}: Klemmen und Unterbrechungen haben keinen Wert"),
            Fehler::LeitungUnbekannt(id) => write!(f, "Leitung {id} gibt es nicht"),
            Fehler::LeitungImWeg(k) => write!(
                f,
                "Geht hier nicht: Leitungen an {k} würden sich falsch verbinden. \
                 Erst diese Leitungen löschen"
            ),
            Fehler::KennzeichenLeer => write!(f, "Kennzeichen darf nicht leer sein"),
            Fehler::StromkreisUnbekannt(n) => write!(f, "Stromkreis \"{n}\" gibt es nicht"),
            Fehler::StromkreisDoppelt(n) => write!(f, "Stromkreis \"{n}\" gibt es schon"),
            Fehler::StromkreisLeer => write!(f, "Name des Stromkreises ist leer"),
            Fehler::RaumUnbekannt(id) => write!(f, "Raum {id} gibt es nicht"),
            Fehler::TextUnbekannt(id) => write!(f, "Text {id} gibt es nicht"),
            Fehler::TextLeer => write!(f, "Text darf nicht leer sein"),
            Fehler::AnschlussLeer => write!(f, "Anschlussnummer darf nicht leer sein"),
            Fehler::AnschlussDoppelt(n) => {
                write!(f, "Anschluss {n} gibt es an diesem Gerät schon")
            }
            Fehler::PinDoppelt { symbol, pin } => {
                write!(f, "Symbol \"{symbol}\": Pin-Nummer {pin} gibt es doppelt")
            }
            Fehler::SymbolPasstNicht { symbol, grund } => {
                write!(f, "Symbol \"{symbol}\" nicht ersetzt: {grund}")
            }
        }
    }
}

impl std::error::Error for Fehler {}
