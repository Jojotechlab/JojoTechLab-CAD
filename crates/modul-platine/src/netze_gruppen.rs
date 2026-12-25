//! Einfache Gruppen (Union-Find), gemeinsam für Netze, Kupfer und Luftlinien.

/// Elemente zu Gruppen verbinden.
pub struct Gruppen(Vec<usize>);

impl Gruppen {
    pub fn neu(n: usize) -> Gruppen {
        Gruppen((0..n).collect())
    }

    /// Vertreter der Gruppe.
    pub fn wurzel(&mut self, mut i: usize) -> usize {
        while self.0[i] != i {
            self.0[i] = self.0[self.0[i]];
            i = self.0[i];
        }
        i
    }

    /// Zwei Gruppen verbinden. `false`, wenn sie schon verbunden waren.
    pub fn verbinden(&mut self, a: usize, b: usize) -> bool {
        let (a, b) = (self.wurzel(a), self.wurzel(b));
        if a == b {
            return false;
        }
        self.0[b] = a;
        true
    }
}
