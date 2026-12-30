//! The part of LaMa's network that sees the whole picture at once: rows and
//! columns are turned into waves by tables, weighed, and turned back.

use crate::Result;
use crate::graph::{With, whole};
use crate::lama::{Build, FAR, kernel};

impl Build {
    /// A step over the waves in the picture, so each place sees all others.
    pub fn everywhere(&mut self, x: &str) -> Result<String> {
        const HALF: usize = FAR / 2;
        let x = self.conv(x, kernel(FAR, HALF, 1, 1), false)?;
        let x = self.even(&x, HALF, None)?;
        let [c, s, ch, sh, ic, is] = self.waves.clone();
        let (r, m) = (
            self.plain("MatMul", &[&x, &c]),
            self.plain("MatMul", &[&x, &s]),
        );
        let real = self.turn(&r, &m, ("Sub", &ch, &sh));
        let other = self.turn(&m, &r, ("Add", &ch, &sh));
        let y = self.op("Concat", &[&real, &other], |n| n.int("axis", 1));
        // The file has both parts of each wave side by side, here all of the
        // one kind stand first.
        let order: Vec<usize> = (0..2)
            .flat_map(|k| (0..HALF).map(move |i| 2 * i + k))
            .collect();
        let w = self.read(FAR * FAR)?;
        let pick = |i: usize| w[order[i / FAR] * FAR + order[i % FAR]];
        let w: Vec<f32> = (0..FAR * FAR).map(pick).collect();
        let w = self.table(&[FAR, FAR, 1, 1], &w);
        let y = self.op("Conv", &[&y, &w], |n| n.ints("kernel_shape", &[1, 1]));
        let y = self.even(&y, FAR, Some(&order))?;
        let mut half = |from: usize| {
            let ends = [from, from + HALF, 1].map(|v| v as i64);
            let name = [self.name(), self.name(), self.name()];
            for (name, v) in name.iter().zip(ends) {
                self.graph.initializer.push(whole(name, &[v]));
            }
            self.plain("Slice", &[&y, &name[0], &name[1], &name[2]])
        };
        let (r, m) = (half(0), half(HALF));
        let real = self.turn(&r, &m, ("Add", &ch, &sh));
        let other = self.turn(&m, &r, ("Sub", &ch, &sh));
        let (a, b) = (
            self.plain("MatMul", &[&real, &ic]),
            self.plain("MatMul", &[&other, &is]),
        );
        let back = self.plain("Add", &[&a, &b]);
        let sum = self.plain("Add", &[&x, &back]);
        self.conv(&sum, kernel(HALF, FAR, 1, 1), false)
    }

    /// `c` times `a`, plus or minus `s` times `b`, down the columns.
    fn turn(&mut self, a: &str, b: &str, (op, c, s): (&str, &str, &str)) -> String {
        let a = self.plain("MatMul", &[c, a]);
        let b = self.plain("MatMul", &[s, b]);
        self.plain(op, &[&a, &b])
    }

    /// The tables for `n` places: rows to waves (two), columns both ways
    /// (two), waves to rows (two).
    pub fn waves(&mut self, n: usize) -> [String; 6] {
        let half = n / 2 + 1;
        let angle = |i: usize, k: usize| std::f64::consts::TAU * ((i * k) % n) as f64 / n as f64;
        let table = |rows: usize, columns: usize, f: &dyn Fn(usize, usize) -> f64| {
            let at = |i: usize| f(i / columns, i % columns) as f32;
            (
                rows,
                columns,
                (0..rows * columns).map(at).collect::<Vec<f32>>(),
            )
        };
        // All but the first and last stand for two waves.
        let twice = |k: usize| if k == 0 || k == n / 2 { 1.0 } else { 2.0 };
        let size = n as f64;
        [
            table(n, half, &|i, k| angle(i, k).cos() / size),
            table(n, half, &|i, k| -angle(i, k).sin() / size),
            table(n, n, &|i, k| angle(i, k).cos()),
            table(n, n, &|i, k| -angle(i, k).sin()),
            table(half, n, &|k, i| angle(i, k).cos() * twice(k) / size),
            table(half, n, &|k, i| -angle(i, k).sin() * twice(k) / size),
        ]
        .map(|(rows, columns, v)| self.table(&[rows, columns], &v))
    }
}
