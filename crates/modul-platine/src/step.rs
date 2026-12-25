//! STEP-Schreiber (ISO 10303-21, AP214), eigene Umsetzung.
//!
//! Kann Quader (auch mit senkrechten Bohrungen) und stehende Zylinder als
//! echte Volumenkörper (B-Rep) mit Farbe schreiben. Das reicht für Platine +
//! Bauteil-Körper in einem 3D-CAD (z. B. SolidCraft).
//!
//! ```text
//! Quader = 8 Ecken, 12 Kanten, 6 Flächen
//!   Fläche = PLANE + Kantenschleife (von außen gesehen gegen den Uhrzeigersinn)
//! Loch   = Kreis oben + Kreis unten + Naht, Wand = CYLINDRICAL_SURFACE
//!          (Normale zeigt ins Loch → Fläche mit .F.)
//! ```

use std::fmt::Write;

/// Ein Quader in mm: kleinste und größte Ecke, Name, Farbe (0..1).
#[derive(Debug, Clone, PartialEq)]
pub struct Quader {
    pub name: String,
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub farbe: [f64; 3],
    /// Senkrechte Bohrungen durch den ganzen Quader: Mitte (x, y), Radius
    pub loecher: Vec<([f64; 2], f64)>,
}

/// Stehender Zylinder (Achse = Z), z. B. LED oder Elko.
#[derive(Debug, Clone, PartialEq)]
pub struct Zylinder {
    pub name: String,
    pub mitte: [f64; 2],
    pub radius: f64,
    pub z: [f64; 2],
    pub farbe: [f64; 3],
}

/// Ein Körper in der STEP-Datei.
#[derive(Debug, Clone, PartialEq)]
pub enum Koerper {
    Quader(Quader),
    Zylinder(Zylinder),
}

/// Kreis-Kante (eine Ecke, Anfang = Ende) mit Naht-Ecke bei Winkel 0.
struct Ring {
    kante: usize,
    ecke: usize,
}

/// Zahl im STEP-Format (immer mit Punkt).
fn zahl(x: f64) -> String {
    let t = format!("{x:.6}");
    // "40.000000" → "40." (STEP braucht den Punkt)
    t.trim_end_matches('0').to_string()
}

fn text(t: &str) -> String {
    // Nur ASCII ist sicher; ' wird verdoppelt
    let t: String = t
        .chars()
        .map(|c| if c.is_ascii() { c } else { '_' })
        .collect();
    format!("'{}'", t.replace('\'', "''"))
}

/// Datei im Aufbau: zählt die Einträge #1, #2 …
struct Schreiber {
    zeilen: String,
    nr: usize,
}

impl Schreiber {
    fn neu(&mut self, inhalt: String) -> usize {
        self.nr += 1;
        let _ = writeln!(self.zeilen, "#{}={inhalt};", self.nr);
        self.nr
    }

    fn punkt(&mut self, p: [f64; 3]) -> usize {
        self.neu(format!(
            "CARTESIAN_POINT('',({},{},{}))",
            zahl(p[0]),
            zahl(p[1]),
            zahl(p[2])
        ))
    }

    fn richtung(&mut self, d: [f64; 3]) -> usize {
        self.neu(format!(
            "DIRECTION('',({},{},{}))",
            zahl(d[0]),
            zahl(d[1]),
            zahl(d[2])
        ))
    }

    /// Achse: Ursprung, Z-Richtung, X-Richtung.
    fn achse(&mut self, o: [f64; 3], z: [f64; 3], x: [f64; 3]) -> usize {
        let (o, z, x) = (self.punkt(o), self.richtung(z), self.richtung(x));
        self.neu(format!("AXIS2_PLACEMENT_3D('',#{o},#{z},#{x})"))
    }

    /// Waagerechter Kreis (von oben gesehen gegen den Uhrzeigersinn).
    fn ring(&mut self, m: [f64; 2], r: f64, z: f64) -> Ring {
        let p = self.punkt([m[0] + r, m[1], z]);
        let ecke = self.neu(format!("VERTEX_POINT('',#{p})"));
        let a = self.achse([m[0], m[1], z], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
        let c = self.neu(format!("CIRCLE('',#{a},{})", zahl(r)));
        let kante = self.neu(format!("EDGE_CURVE('',#{ecke},#{ecke},#{c},.T.)"));
        Ring { kante, ecke }
    }

    /// Senkrechte Naht von Ring `u` nach Ring `o` (bei Winkel 0).
    fn naht(&mut self, m: [f64; 2], r: f64, z: [f64; 2], u: &Ring, o: &Ring) -> usize {
        let p = self.punkt([m[0] + r, m[1], z[0]]);
        let d = self.richtung([0.0, 0.0, 1.0]);
        let v = self.neu(format!("VECTOR('',#{d},{})", zahl(z[1] - z[0])));
        let l = self.neu(format!("LINE('',#{p},#{v})"));
        self.neu(format!("EDGE_CURVE('',#{},#{},#{l},.T.)", u.ecke, o.ecke))
    }

    /// Schleife aus (Kante, vorwärts?).
    fn schleife(&mut self, kanten: &[(usize, bool)]) -> usize {
        let oe: Vec<String> = kanten
            .iter()
            .map(|&(k, vor)| {
                let s = if vor { ".T." } else { ".F." };
                format!("#{}", self.neu(format!("ORIENTED_EDGE('',*,*,#{k},{s})")))
            })
            .collect();
        self.neu(format!("EDGE_LOOP('',({}))", oe.join(",")))
    }

    /// Zylinderwand zwischen zwei Ringen. `innen` = Loch (Normale zur Achse).
    fn wand(&mut self, m: [f64; 2], r: f64, z: [f64; 2], u: &Ring, o: &Ring, innen: bool) -> usize {
        let n = self.naht(m, r, z, u, o);
        let s = if innen {
            self.schleife(&[(o.kante, true), (n, false), (u.kante, false), (n, true)])
        } else {
            self.schleife(&[(u.kante, true), (n, true), (o.kante, false), (n, false)])
        };
        let b = self.neu(format!("FACE_OUTER_BOUND('',#{s},.T.)"));
        let a = self.achse([m[0], m[1], z[0]], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
        let c = self.neu(format!("CYLINDRICAL_SURFACE('',#{a},{})", zahl(r)));
        let sinn = if innen { ".F." } else { ".T." };
        self.neu(format!("ADVANCED_FACE('',(#{b}),#{c},{sinn})"))
    }

    /// Ebene Fläche nur aus einem Ring (Deckel/Boden eines Zylinders).
    fn deckel(&mut self, m: [f64; 2], z: f64, ring: &Ring, oben: bool) -> usize {
        let s = self.schleife(&[(ring.kante, oben)]);
        let b = self.neu(format!("FACE_OUTER_BOUND('',#{s},.T.)"));
        let n = if oben { 1.0 } else { -1.0 };
        let a = self.achse([m[0], m[1], z], [0.0, 0.0, n], [1.0, 0.0, 0.0]);
        let e = self.neu(format!("PLANE('',#{a})"));
        self.neu(format!("ADVANCED_FACE('',(#{b}),#{e},.T.)"))
    }

    /// Stehender Zylinder als MANIFOLD_SOLID_BREP.
    fn zylinder(&mut self, zy: &Zylinder) -> usize {
        let (m, r, z) = (zy.mitte, zy.radius, zy.z);
        let u = self.ring(m, r, z[0]);
        let o = self.ring(m, r, z[1]);
        let w = self.wand(m, r, z, &u, &o, false);
        let d = self.deckel(m, z[1], &o, true);
        let b = self.deckel(m, z[0], &u, false);
        let h = self.neu(format!("CLOSED_SHELL('',(#{w},#{d},#{b}))"));
        self.neu(format!("MANIFOLD_SOLID_BREP({},#{h})", text(&zy.name)))
    }

    /// Quader als MANIFOLD_SOLID_BREP, gibt dessen Nummer zurück.
    fn quader(&mut self, q: &Quader) -> usize {
        let ecke = |i: usize, j: usize, k: usize| {
            [
                if i == 0 { q.min[0] } else { q.max[0] },
                if j == 0 { q.min[1] } else { q.max[1] },
                if k == 0 { q.min[2] } else { q.max[2] },
            ]
        };
        // Ecken: Index = i + 2j + 4k
        let mut lage = [[0.0; 3]; 8];
        let mut ecken = [0usize; 8];
        for (n, e) in ecken.iter_mut().enumerate() {
            lage[n] = ecke(n & 1, (n >> 1) & 1, (n >> 2) & 1);
            let p = self.punkt(lage[n]);
            *e = self.neu(format!("VERTEX_POINT('',#{p})"));
        }
        // Kanten: zwischen Ecken, die sich in genau einer Achse unterscheiden
        let mut kanten: Vec<(usize, usize, usize)> = Vec::new();
        for a in 0..8 {
            for bit in [1, 2, 4] {
                let b = a | bit;
                if b != a {
                    let d: Vec<f64> = (0..3).map(|i| lage[b][i] - lage[a][i]).collect();
                    let laenge = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                    let r = self.richtung([d[0] / laenge, d[1] / laenge, d[2] / laenge]);
                    let v = self.neu(format!("VECTOR('',#{r},{})", zahl(laenge)));
                    let p = self.punkt(lage[a]);
                    let l = self.neu(format!("LINE('',#{p},#{v})"));
                    let k = self.neu(format!(
                        "EDGE_CURVE('',#{},#{},#{l},.T.)",
                        ecken[a], ecken[b]
                    ));
                    kanten.push((a, b, k));
                }
            }
        }
        // Flächen: Ecken gegen den Uhrzeigersinn von außen, Normale
        let flaechen: [([usize; 4], [f64; 3]); 6] = [
            ([0, 2, 3, 1], [0.0, 0.0, -1.0]),
            ([4, 5, 7, 6], [0.0, 0.0, 1.0]),
            ([0, 1, 5, 4], [0.0, -1.0, 0.0]),
            ([2, 6, 7, 3], [0.0, 1.0, 0.0]),
            ([0, 4, 6, 2], [-1.0, 0.0, 0.0]),
            ([1, 3, 7, 5], [1.0, 0.0, 0.0]),
        ];
        // Löcher: Ringe unten/oben und Wand
        let mut ringe = Vec::new();
        let mut ids = Vec::new();
        let hoehe = [q.min[2], q.max[2]];
        for &(m, r) in &q.loecher {
            let u = self.ring(m, r, hoehe[0]);
            let o = self.ring(m, r, hoehe[1]);
            ids.push(self.wand(m, r, hoehe, &u, &o, true));
            ringe.push((u, o));
        }
        for (nr, (e, normale)) in flaechen.into_iter().enumerate() {
            let mut oe = Vec::new();
            for i in 0..4 {
                let (a, b) = (e[i], e[(i + 1) % 4]);
                let (k, vor) = kanten
                    .iter()
                    .find_map(|&(x, y, k)| {
                        if (x, y) == (a, b) {
                            Some((k, true))
                        } else if (x, y) == (b, a) {
                            Some((k, false))
                        } else {
                            None
                        }
                    })
                    .expect("Kante fehlt");
                let s = if vor { ".T." } else { ".F." };
                oe.push(self.neu(format!("ORIENTED_EDGE('',*,*,#{k},{s})")));
            }
            let liste: Vec<String> = oe.iter().map(|n| format!("#{n}")).collect();
            let schleife = self.neu(format!("EDGE_LOOP('',({}))", liste.join(",")));
            let rand = self.neu(format!("FACE_OUTER_BOUND('',#{schleife},.T.)"));
            // Unten (0) und oben (1): Lochränder als innere Grenzen
            let mut grenzen = vec![format!("#{rand}")];
            for (u, o) in ringe.iter().filter(|_| nr < 2) {
                let s = if nr == 0 {
                    self.schleife(&[(u.kante, true)])
                } else {
                    self.schleife(&[(o.kante, false)])
                };
                grenzen.push(format!("#{}", self.neu(format!("FACE_BOUND('',#{s},.T.)"))));
            }
            let p = self.punkt(lage[e[0]]);
            let n = self.richtung(normale);
            let d: Vec<f64> = (0..3).map(|i| lage[e[1]][i] - lage[e[0]][i]).collect();
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            let r = self.richtung([d[0] / l, d[1] / l, d[2] / l]);
            let achse = self.neu(format!("AXIS2_PLACEMENT_3D('',#{p},#{n},#{r})"));
            let ebene = self.neu(format!("PLANE('',#{achse})"));
            ids.push(self.neu(format!(
                "ADVANCED_FACE('',({}),#{ebene},.T.)",
                grenzen.join(",")
            )));
        }
        let liste: Vec<String> = ids.iter().map(|n| format!("#{n}")).collect();
        let huelle = self.neu(format!("CLOSED_SHELL('',({}))", liste.join(",")));
        self.neu(format!("MANIFOLD_SOLID_BREP({},#{huelle})", text(&q.name)))
    }

    /// Farbe an einen Körper hängen.
    fn farbe(&mut self, koerper: usize, f: [f64; 3]) -> usize {
        let c = self.neu(format!(
            "COLOUR_RGB('',{},{},{})",
            zahl(f[0]),
            zahl(f[1]),
            zahl(f[2])
        ));
        let a = self.neu(format!("FILL_AREA_STYLE_COLOUR('',#{c})"));
        let b = self.neu(format!("FILL_AREA_STYLE('',(#{a}))"));
        let s = self.neu(format!("SURFACE_STYLE_FILL_AREA(#{b})"));
        let d = self.neu(format!("SURFACE_SIDE_STYLE('',(#{s}))"));
        let u = self.neu(format!("SURFACE_STYLE_USAGE(.BOTH.,#{d})"));
        let p = self.neu(format!("PRESENTATION_STYLE_ASSIGNMENT((#{u}))"));
        self.neu(format!("STYLED_ITEM('color',(#{p}),#{koerper})"))
    }
}

/// Ganze STEP-Datei mit allen Körpern als ein Teil.
pub fn step(name: &str, koerper_liste: &[Koerper]) -> String {
    let mut s = Schreiber {
        zeilen: String::new(),
        nr: 0,
    };
    let app = s.neu("APPLICATION_CONTEXT('automotive design')".into());
    s.neu(format!(
        "APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,#{app})"
    ));
    let pc = s.neu(format!("PRODUCT_CONTEXT('',#{app},'mechanical')"));
    let pr = s.neu(format!("PRODUCT({},{},'',(#{pc}))", text(name), text(name)));
    let pdf = s.neu(format!("PRODUCT_DEFINITION_FORMATION('','',#{pr})"));
    let pdc = s.neu(format!(
        "PRODUCT_DEFINITION_CONTEXT('part definition',#{app},'design')"
    ));
    let pd = s.neu(format!("PRODUCT_DEFINITION('design','',#{pdf},#{pdc})"));
    let pds = s.neu(format!("PRODUCT_DEFINITION_SHAPE('','',#{pd})"));
    let mm = s.neu("(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))".into());
    let rad = s.neu("(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.))".into());
    let sr = s.neu("(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT())".into());
    let genau = s.neu(format!(
        "UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-07),#{mm},'distance_accuracy_value','confusion accuracy')"
    ));
    let ctx = s.neu(format!(
        "(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#{genau}))GLOBAL_UNIT_ASSIGNED_CONTEXT((#{mm},#{rad},#{sr}))REPRESENTATION_CONTEXT('Context #1','3D Context with UNIT and UNCERTAINTY'))"
    ));
    let o = s.punkt([0.0; 3]);
    let z = s.richtung([0.0, 0.0, 1.0]);
    let x = s.richtung([1.0, 0.0, 0.0]);
    let achse = s.neu(format!("AXIS2_PLACEMENT_3D('',#{o},#{z},#{x})"));
    let mut koerper = Vec::new();
    let mut farben = Vec::new();
    for k in koerper_liste {
        let (nr, farbe) = match k {
            Koerper::Quader(q) => (s.quader(q), q.farbe),
            Koerper::Zylinder(z) => (s.zylinder(z), z.farbe),
        };
        farben.push(s.farbe(nr, farbe));
        koerper.push(nr);
    }
    let mut teile = vec![format!("#{achse}")];
    teile.extend(koerper.iter().map(|k| format!("#{k}")));
    let rep = s.neu(format!(
        "ADVANCED_BREP_SHAPE_REPRESENTATION({},({}),#{ctx})",
        text(name),
        teile.join(",")
    ));
    s.neu(format!("SHAPE_DEFINITION_REPRESENTATION(#{pds},#{rep})"));
    let f: Vec<String> = farben.iter().map(|k| format!("#{k}")).collect();
    s.neu(format!(
        "MECHANICAL_DESIGN_GEOMETRIC_PRESENTATION_REPRESENTATION('',({}),#{ctx})",
        f.join(",")
    ));
    let mut t = String::from("ISO-10303-21;\nHEADER;\n");
    let _ = writeln!(t, "FILE_DESCRIPTION(('JojoTechLab CAD Platine 3D'),'2;1');");
    let _ = writeln!(
        t,
        "FILE_NAME({},'',(''),(''),'JojoTechLab CAD','JojoTechLab CAD','');",
        text(&format!("{name}.step"))
    );
    t.push_str("FILE_SCHEMA(('AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }'));\nENDSEC;\nDATA;\n");
    t.push_str(&s.zeilen);
    t.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quader_hat_alle_teile() {
        let q = Quader {
            name: "Platine".into(),
            min: [0.0, 0.0, 0.0],
            max: [40.0, 30.0, 1.6],
            farbe: [0.1, 0.5, 0.2],
            loecher: Vec::new(),
        };
        let t = step(
            "Test",
            &[
                Koerper::Quader(q.clone()),
                Koerper::Quader(Quader {
                    name: "R'1".into(),
                    ..q
                }),
            ],
        );
        assert!(t.starts_with("ISO-10303-21;"));
        assert!(t.ends_with("END-ISO-10303-21;\n"));
        let n = |s: &str| t.matches(s).count();
        assert_eq!(n("=MANIFOLD_SOLID_BREP("), 2);
        assert_eq!(n("=ADVANCED_FACE("), 12);
        assert_eq!(n("=EDGE_CURVE("), 24);
        assert_eq!(n("=VERTEX_POINT("), 16);
        assert_eq!(n("=STYLED_ITEM("), 2);
        assert!(t.contains("'R''1'"));
        assert_eq!(zahl(1.6), "1.6");
        assert_eq!(zahl(40.0), "40.");
    }
}

#[cfg(test)]
mod rund_tests {
    use super::*;

    #[test]
    fn loch_und_zylinder() {
        let platte = Quader {
            name: "Platine".into(),
            min: [0.0, 0.0, 0.0],
            max: [40.0, 30.0, 1.6],
            farbe: [0.1, 0.5, 0.2],
            loecher: vec![([10.0, 10.0], 0.5), ([20.0, 15.0], 1.6)],
        };
        let led = Zylinder {
            name: "-P1".into(),
            mitte: [30.0, 10.0],
            radius: 2.5,
            z: [1.6, 10.0],
            farbe: [0.9, 0.1, 0.1],
        };
        let t = step("Test", &[Koerper::Quader(platte), Koerper::Zylinder(led)]);
        let n = |s: &str| t.matches(s).count();
        // 6 Seiten + 2 Lochwände + 3 Zylinderflächen
        assert_eq!(n("=ADVANCED_FACE("), 11);
        assert_eq!(n("=CYLINDRICAL_SURFACE("), 3);
        // 2 Ringe pro Loch + 2 beim Zylinder
        assert_eq!(n("=CIRCLE("), 6);
        // Lochränder als innere Grenzen in Ober- und Unterseite
        assert_eq!(n("=FACE_BOUND("), 4);
        assert_eq!(n("=MANIFOLD_SOLID_BREP("), 2);
    }
}
