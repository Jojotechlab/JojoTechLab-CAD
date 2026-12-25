//! Rückgängig / Wiederholen.
//!
//! Einfache Lösung: Vor jeder Änderung wird der ganze Stand gemerkt.
//! Für ganze Projekte gibt es `ProjektVerlauf` (braucht viel weniger Speicher).

/// Höchstens so viele Schritte zurück.
pub const MAX_SCHRITTE: usize = 100;

/// Verlauf von Ständen (z. B. `SymbolDef`).
#[derive(Debug, Clone)]
pub struct Verlauf<T: Clone> {
    zurueck: Vec<T>,
    vor: Vec<T>,
}

impl<T: Clone> Default for Verlauf<T> {
    fn default() -> Self {
        Self::neu()
    }
}

impl<T: Clone> Verlauf<T> {
    pub fn neu() -> Self {
        Verlauf {
            zurueck: Vec::new(),
            vor: Vec::new(),
        }
    }

    /// VOR einer Änderung aufrufen: Stand merken. Löscht "Wiederholen".
    pub fn merken(&mut self, stand: &T) {
        self.zurueck.push(stand.clone());
        if self.zurueck.len() > MAX_SCHRITTE {
            self.zurueck.remove(0);
        }
        self.vor.clear();
    }

    /// Einen Schritt zurück. `false`, wenn nichts da ist.
    pub fn rueckgaengig(&mut self, stand: &mut T) -> bool {
        match self.zurueck.pop() {
            Some(alt) => {
                self.vor.push(std::mem::replace(stand, alt));
                true
            }
            None => false,
        }
    }

    /// Einen Schritt wieder vor. `false`, wenn nichts da ist.
    pub fn wiederholen(&mut self, stand: &mut T) -> bool {
        match self.vor.pop() {
            Some(neu) => {
                self.zurueck.push(std::mem::replace(stand, neu));
                true
            }
            None => false,
        }
    }

    /// Stand, den `rueckgaengig` als Nächstes holt.
    pub(crate) fn letzter(&self) -> Option<&T> {
        self.zurueck.last()
    }

    /// Stand, den `wiederholen` als Nächstes holt.
    pub(crate) fn naechster(&self) -> Option<&T> {
        self.vor.last()
    }

    /// Alle Stände zum Zurückgehen, ältester zuerst.
    pub(crate) fn staende(&self) -> &[T] {
        &self.zurueck
    }

    pub fn kann_zurueck(&self) -> bool {
        !self.zurueck.is_empty()
    }

    pub fn kann_vor(&self) -> bool {
        !self.vor.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zurueck_und_vor() {
        let mut v = Verlauf::neu();
        let mut zahl = 1;
        v.merken(&zahl);
        zahl = 2;
        v.merken(&zahl);
        zahl = 3;
        assert!(v.rueckgaengig(&mut zahl));
        assert_eq!(zahl, 2);
        assert!(v.rueckgaengig(&mut zahl));
        assert_eq!(zahl, 1);
        assert!(!v.rueckgaengig(&mut zahl));
        assert!(v.wiederholen(&mut zahl));
        assert_eq!(zahl, 2);
        // neue Änderung löscht "Wiederholen"
        v.merken(&zahl);
        zahl = 7;
        assert!(!v.kann_vor());
        assert!(v.rueckgaengig(&mut zahl));
        assert_eq!(zahl, 2);
    }

    #[test]
    fn begrenzt_auf_max_schritte() {
        let mut v = Verlauf::neu();
        for i in 0..(MAX_SCHRITTE + 20) {
            v.merken(&i);
        }
        let mut x = 0;
        let mut n = 0;
        while v.rueckgaengig(&mut x) {
            n += 1;
        }
        assert_eq!(n, MAX_SCHRITTE);
        assert_eq!(x, 20); // die ältesten 20 sind weg
    }
}
