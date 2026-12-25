//! Kleiner Leser für S-Ausdrücke, wie KiCad sie benutzt: `(name wert (kind ...))`.

/// Ein Knoten: Atom (Wort, Zahl oder "Text") oder Liste.
#[derive(Debug, Clone, PartialEq)]
pub enum Knoten {
    Atom(String),
    Liste(Vec<Knoten>),
}

impl Knoten {
    /// Name einer Liste = erstes Atom, z. B. "symbol" bei `(symbol "R" ...)`.
    pub fn name(&self) -> Option<&str> {
        match self {
            Knoten::Liste(k) => k.first().and_then(Knoten::atom),
            Knoten::Atom(_) => None,
        }
    }

    pub fn atom(&self) -> Option<&str> {
        match self {
            Knoten::Atom(a) => Some(a),
            Knoten::Liste(_) => None,
        }
    }

    /// Alle Kinder (ohne den Namen).
    pub fn kinder(&self) -> &[Knoten] {
        match self {
            Knoten::Liste(k) if !k.is_empty() => &k[1..],
            _ => &[],
        }
    }

    /// Erstes Kind mit diesem Namen.
    pub fn kind(&self, name: &str) -> Option<&Knoten> {
        self.kinder().iter().find(|k| k.name() == Some(name))
    }

    /// Alle Kinder mit diesem Namen.
    pub fn alle<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Knoten> + 'a {
        self.kinder().iter().filter(move |k| k.name() == Some(name))
    }

    /// n-tes Atom nach dem Namen als Text.
    pub fn text(&self, n: usize) -> Option<&str> {
        self.kinder().get(n).and_then(Knoten::atom)
    }

    /// n-tes Atom nach dem Namen als Zahl.
    pub fn zahl(&self, n: usize) -> Option<f64> {
        self.text(n)?.parse().ok()
    }
}

/// Fehler beim Lesen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeseFehler(pub String);

/// Text in einen Knoten-Baum lesen.
pub fn lesen(text: &str) -> Result<Knoten, LeseFehler> {
    let mut zeichen = text.chars().peekable();
    let mut stapel: Vec<Vec<Knoten>> = Vec::new();
    let mut fertig: Option<Knoten> = None;
    while let Some(&c) = zeichen.peek() {
        match c {
            '(' => {
                zeichen.next();
                stapel.push(Vec::new());
            }
            ')' => {
                zeichen.next();
                let liste = stapel
                    .pop()
                    .ok_or_else(|| LeseFehler("zu viele ')'".into()))?;
                match stapel.last_mut() {
                    Some(oben) => oben.push(Knoten::Liste(liste)),
                    None => {
                        fertig = Some(Knoten::Liste(liste));
                        break;
                    }
                }
            }
            '"' => {
                zeichen.next();
                let mut s = String::new();
                loop {
                    match zeichen.next() {
                        Some('\\') => {
                            if let Some(n) = zeichen.next() {
                                s.push(if n == 'n' { '\n' } else { n });
                            }
                        }
                        Some('"') => break,
                        Some(x) => s.push(x),
                        None => return Err(LeseFehler("Text ohne Ende (\")".into())),
                    }
                }
                stapel
                    .last_mut()
                    .ok_or_else(|| LeseFehler("Text außerhalb einer Liste".into()))?
                    .push(Knoten::Atom(s));
            }
            c if c.is_whitespace() => {
                zeichen.next();
            }
            _ => {
                let mut s = String::new();
                while let Some(&x) = zeichen.peek() {
                    if x.is_whitespace() || x == '(' || x == ')' || x == '"' {
                        break;
                    }
                    s.push(x);
                    zeichen.next();
                }
                stapel
                    .last_mut()
                    .ok_or_else(|| LeseFehler("Wort außerhalb einer Liste".into()))?
                    .push(Knoten::Atom(s));
            }
        }
    }
    fertig.ok_or_else(|| LeseFehler("Datei endet zu früh (fehlt ')'?)".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn liste_mit_text_und_zahl() {
        let k = lesen(r#"(a "b c" 1.5 (d 2) (d 3))"#).unwrap();
        assert_eq!(k.name(), Some("a"));
        assert_eq!(k.text(0), Some("b c"));
        assert_eq!(k.zahl(1), Some(1.5));
        assert_eq!(k.alle("d").count(), 2);
        assert_eq!(k.kind("d").unwrap().zahl(0), Some(2.0));
    }

    #[test]
    fn fehler_werden_erkannt() {
        assert!(lesen("(a (b)").is_err());
        assert!(lesen("(a \"offen)").is_err());
        assert!(lesen("").is_err());
    }
}
