//! Ergebnis für ein Fenster merken, solange der Plan gleich bleibt.

use std::rc::Rc;

/// Gemerktes Ergebnis zu einer Plan-Nummer (siehe `ElektroCadApp::plan_nummer`).
pub(crate) struct Gemerkt<T>(Option<(u64, Rc<T>)>);

impl<T> Default for Gemerkt<T> {
    fn default() -> Self {
        Gemerkt(None)
    }
}

impl<T> Gemerkt<T> {
    /// Ergebnis holen. Gerechnet wird nur bei einem neuen Plan. `nummer` = `None`:
    /// der Plan wird gerade geändert, dann immer rechnen und nichts merken.
    pub(crate) fn holen(&mut self, nummer: Option<u64>, rechnen: impl FnOnce() -> T) -> Rc<T> {
        match (&self.0, nummer) {
            (Some((alt, wert)), Some(neu)) if *alt == neu => wert.clone(),
            _ => {
                let wert = Rc::new(rechnen());
                self.0 = nummer.map(|n| (n, wert.clone()));
                wert
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rechnet_nur_bei_neuer_nummer() {
        let mut g = Gemerkt::default();
        assert_eq!(*g.holen(Some(1), || 10), 10);
        assert_eq!(*g.holen(Some(1), || 11), 10);
        assert_eq!(*g.holen(Some(2), || 12), 12);
        // Während einer Änderung nie etwas Altes zeigen oder merken
        assert_eq!(*g.holen(None, || 13), 13);
        assert_eq!(*g.holen(Some(2), || 14), 14);
    }
}
