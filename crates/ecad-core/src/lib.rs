//! Kern: Datenmodell, Netzliste, Kennzeichnung und Prüfregeln.
//!
//! Dieses Crate hat keine GUI und keine Abhängigkeiten nach oben.
//! Alle anderen Crates bauen darauf auf.

pub mod aufbau;
pub mod blattbild;
pub mod ebenen;
pub mod footprint;
pub mod formblatt;
pub mod geometrie;
pub mod geraete;
pub mod grafik;
pub mod grundriss;
pub mod kabel;
pub mod kupfer;
pub mod merkmal;
pub mod modell;
pub mod netze;
pub mod pinbelegung;
pub mod platine;
pub mod potenziale;
pub mod rahmen;
pub mod schnell;
pub mod strecken;
pub mod strichschrift;
pub mod stromkreise;
pub mod stueckliste;
pub mod suchen;
pub mod teilplan;
pub mod texte;
pub mod uebersetzen;
pub mod variablen;
pub mod verbund;
pub mod vergleich;
pub mod verweise;
pub mod verzweigung;

pub use aufbau::{Einbau, Hutschiene, Kanal, Montageplatte};
pub use ebenen::{Ebenen, Verborgen};
pub use footprint::{Footprint, FootprintFehler, Pad, PadArt, PadForm};
pub use formblatt::Formblatt;
pub use geometrie::{Drehung, Laenge, Lage, Punkt};
pub use geraete::{
    Geraete, KlemmenEintrag, KontaktEintrag, klemmenleisten, kontaktspiegel, querverweis,
};
pub use grafik::Form;
pub use grundriss::Raum;
pub use kabel::Kabel;
pub use kupfer::{Kupferflaeche, Kupferlage, Kupferregeln, Leiterbahn, Via};
pub use merkmal::Merkmal;
pub use modell::{
    Artikel, Bauteil, Blatt, Fehler, Getauscht, Id, Leitung, PinArt, PinDef, Projekt, Quelle,
    SymbolArt, SymbolDef, SymbolUnterschied, Umbenannt, Verschiebung, WERT, geraet_von,
    getauscht_text,
};
pub use netze::{
    Anschluss, Netz, NetzSpeicher, Netzliste, alle_netzlisten, netzliste, potenzial_anschluesse,
};
pub use platine::{Platine, PlatinenPad, PlatinenTeil};
pub use potenziale::{Art, Farbe, Potenzial, Schiene, SchienenSatz};
pub use rahmen::{
    Blattformat, Feld, Papier, Rechteck, Schriftfeld, SchriftfeldInhalt, SchriftfeldZelle, Vorlage,
    VorlageFehler, seitenverweis,
};
pub use stromkreise::Stromkreis;
pub use teilplan::Teilplan;
pub use texte::Textfeld;
pub use verweise::{SchienenVerweis, schienen_verweise};

/// Name des Crates, für Diagnose und Versionsanzeige.
pub const NAME: &str = env!("CARGO_PKG_NAME");

/// Version von JojoTechLab CAD.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
