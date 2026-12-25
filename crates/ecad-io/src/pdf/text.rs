//! Text für die PDF-Standardschrift: Umwandlung nach WinAnsi und Textbreite.

use super::helvetica::BREITEN;

/// Text als WinAnsi-Bytes. Zeichen, die es dort nicht gibt, werden ersetzt
/// (Ω → "Ohm", ≤ → "<=", …) oder als "?" ausgegeben.
pub fn winansi(text: &str) -> Vec<u8> {
    let mut aus = Vec::with_capacity(text.len());
    for c in text.chars() {
        let code = c as u32;
        let b = match c {
            ' '..='~' => Some(code as u8),
            '\u{A0}'..='\u{FF}' => Some(code as u8),
            '€' => Some(0x80),
            '‚' => Some(0x82),
            '„' => Some(0x84),
            '…' => Some(0x85),
            '‘' => Some(0x91),
            '’' => Some(0x92),
            '“' => Some(0x93),
            '”' => Some(0x94),
            '•' => Some(0x95),
            '–' => Some(0x96),
            '—' => Some(0x97),
            '™' => Some(0x99),
            _ => None,
        };
        match (b, c) {
            (Some(b), _) => aus.push(b),
            (None, 'Ω') => aus.extend(b"Ohm"),
            (None, '≤') => aus.extend(b"<="),
            (None, '≥') => aus.extend(b">="),
            (None, '→') => aus.extend(b"->"),
            (None, '←') => aus.extend(b"<-"),
            (None, '\t') => aus.push(b' '),
            _ => aus.push(b'?'),
        }
    }
    aus
}

/// Breite eines Texts in derselben Einheit wie `groesse` (hier mm).
pub fn text_breite(text: &str, groesse: f64) -> f64 {
    let summe: u32 = winansi(text)
        .iter()
        .map(|&b| BREITEN.get(b as usize - 32).copied().unwrap_or(556) as u32)
        .sum();
    summe as f64 / 1000.0 * groesse
}
