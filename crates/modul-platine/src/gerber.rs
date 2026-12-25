//! Gerber-Schreiber (RS-274X, eigene Umsetzung nach der offenen Gerber-Spezifikation).
//!
//! - Einheit mm, Format 4.6: Koordinate in nm = Zahl in der Datei (1 nm = 0,000001 mm)
//! - Y zeigt in Gerber nach OBEN, bei uns nach unten → Y wird umgedreht
//! - Blenden (Apertures) D10, D11 … werden automatisch angelegt
//!
//! ```text
//! %FSLAX46Y46*%   Format      D10*        Blende wählen
//! %MOMM*%         mm          X…Y…D02*    hinfahren
//! %ADD10C,0.25*%  Blende      X…Y…D01*    Linie ziehen
//!                             X…Y…D03*    Blende "stempeln" (Pad)
//! ```

use std::fmt::Write;

use ecad_core::Punkt;

/// Blende = Werkzeugform des Fotoplotters, Maße in nm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blende {
    Kreis(i64),
    Rechteck(i64, i64),
    /// Langloch (Rechteck mit runden Enden)
    Oval(i64, i64),
}

/// nm → mm-Text ohne überflüssige Nullen.
fn mm_text(nm: i64) -> String {
    let t = format!("{:.6}", nm as f64 / 1e6);
    let t = t.trim_end_matches('0').trim_end_matches('.');
    if t.is_empty() || t == "-" {
        "0".into()
    } else {
        t.into()
    }
}

impl Blende {
    fn definition(self) -> String {
        match self {
            Blende::Kreis(d) => format!("C,{}", mm_text(d)),
            Blende::Rechteck(b, h) => format!("R,{}X{}", mm_text(b), mm_text(h)),
            Blende::Oval(b, h) => format!("O,{}X{}", mm_text(b), mm_text(h)),
        }
    }
}

/// Eine Gerber-Datei im Aufbau.
pub struct Gerber {
    blenden: Vec<Blende>,
    aktiv: Option<usize>,
    koerper: String,
    kopf: String,
}

/// Koordinate: X wie es ist, Y umgedreht.
fn xy(p: Punkt) -> String {
    format!("X{}Y{}", p.x.0, -p.y.0)
}

impl Gerber {
    /// Neue Datei. `funktion` ist das X2-Attribut, z. B. "Copper,L1,Top".
    pub fn neu(funktion: &str, polaritaet_positiv: bool) -> Gerber {
        let mut kopf = String::new();
        let _ = writeln!(
            kopf,
            "%TF.GenerationSoftware,JojoTechLab CAD,modul-platine*%"
        );
        let _ = writeln!(kopf, "%TF.FileFunction,{funktion}*%");
        let p = if polaritaet_positiv {
            "Positive"
        } else {
            "Negative"
        };
        let _ = writeln!(kopf, "%TF.FilePolarity,{p}*%");
        let _ = writeln!(kopf, "%FSLAX46Y46*%");
        let _ = writeln!(kopf, "%MOMM*%");
        let _ = writeln!(kopf, "%LPD*%");
        Gerber {
            blenden: Vec::new(),
            aktiv: None,
            koerper: String::new(),
            kopf,
        }
    }

    /// Blende wählen (legt sie bei Bedarf an).
    fn waehlen(&mut self, b: Blende) {
        let i = match self.blenden.iter().position(|x| *x == b) {
            Some(i) => i,
            None => {
                self.blenden.push(b);
                self.blenden.len() - 1
            }
        };
        if self.aktiv != Some(i) {
            let _ = writeln!(self.koerper, "D{}*", i + 10);
            self.aktiv = Some(i);
        }
    }

    /// Form an einer Stelle stempeln (Pad, Via).
    pub fn stempeln(&mut self, b: Blende, p: Punkt) {
        self.waehlen(b);
        let _ = writeln!(self.koerper, "{}D03*", xy(p));
    }

    /// Linienzug mit runder Blende (Leiterbahn, Druck, Umriss).
    pub fn linie(&mut self, breite: i64, punkte: &[Punkt]) {
        if punkte.len() < 2 {
            return;
        }
        self.waehlen(Blende::Kreis(breite));
        let _ = writeln!(self.koerper, "{}D02*", xy(punkte[0]));
        for p in &punkte[1..] {
            let _ = writeln!(self.koerper, "{}D01*", xy(*p));
        }
    }

    /// Polarität: `true` = ab jetzt wird gelöscht (LPC), `false` = gezeichnet (LPD).
    pub fn loeschen(&mut self, an: bool) {
        let _ = writeln!(self.koerper, "%LP{}*%", if an { "C" } else { "D" });
    }

    /// Gefüllte Fläche (Region).
    pub fn flaeche(&mut self, punkte: &[Punkt]) {
        if punkte.len() < 3 {
            return;
        }
        let _ = writeln!(self.koerper, "G36*");
        let _ = writeln!(self.koerper, "{}D02*", xy(punkte[0]));
        for p in &punkte[1..] {
            let _ = writeln!(self.koerper, "{}D01*", xy(*p));
        }
        let _ = writeln!(self.koerper, "{}D01*", xy(punkte[0]));
        let _ = writeln!(self.koerper, "G37*");
    }

    /// Fertige Datei als Text.
    pub fn fertig(self) -> String {
        let mut t = self.kopf;
        for (i, b) in self.blenden.iter().enumerate() {
            let _ = writeln!(t, "%ADD{}{}*%", i + 10, b.definition());
        }
        t.push_str(&self.koerper);
        t.push_str("M02*\n");
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecad_core::Laenge;

    #[test]
    fn zahlen_und_blenden() {
        assert_eq!(mm_text(250_000), "0.25");
        assert_eq!(mm_text(1_000_000), "1");
        assert_eq!(mm_text(0), "0");
        let mut g = Gerber::neu("Copper,L1,Top", true);
        let p = Punkt::neu(Laenge::mm(1), Laenge::mm(2));
        g.stempeln(Blende::Rechteck(1_600_000, 1_600_000), p);
        g.stempeln(Blende::Rechteck(1_600_000, 1_600_000), p);
        g.linie(250_000, &[p, Punkt::mm(5, 2)]);
        let t = g.fertig();
        assert!(t.contains("%ADD10R,1.6X1.6*%"));
        assert!(t.contains("%ADD11C,0.25*%"));
        // Y umgedreht, Blende nur einmal gewählt
        assert!(t.contains("X1000000Y-2000000D03*"));
        assert_eq!(t.matches("D10*").count(), 1);
        assert!(t.ends_with("M02*\n"));
    }
}
