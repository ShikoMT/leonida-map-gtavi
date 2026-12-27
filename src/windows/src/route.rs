//! Camino por las calles hasta el destino (la línea rosa del minimapa).
//! Es el más corto sobre nuestros datos: no conoce manos ni atajos del juego.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::path::Path;

pub type P = [f32; 2];

pub struct RoadGraph {
    nodes: Vec<P>,
    links: Vec<Vec<(u32, f32)>>,
    segs: Vec<[u32; 2]>,
}

fn dist(a: P, b: P) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Punto del tramo `a`-`b` más cercano a `p`.
fn nearest_on(a: P, b: P, p: P) -> P {
    let d = [b[0] - a[0], b[1] - a[1]];
    let l = d[0] * d[0] + d[1] * d[1];
    let t = if l > 0.0 { (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l).clamp(0.0, 1.0) } else { 0.0 };
    [a[0] + d[0] * t, a[1] + d[1] * t]
}

impl RoadGraph {
    pub fn load(data_dir: &Path) -> Option<Self> {
        #[derive(serde::Deserialize)]
        struct Raw {
            segs: Vec<Vec<f32>>,
        }
        let text = std::fs::read_to_string(data_dir.join("streets.json")).ok()?;
        let raw: Raw = serde_json::from_str(&text).ok()?;
        Some(Self::new(raw.segs.iter().filter(|s| s.len() >= 4).map(|s| [[s[0], s[1]], [s[2], s[3]]])))
    }

    pub fn new(segs: impl Iterator<Item = [P; 2]>) -> Self {
        let mut g = Self { nodes: Vec::new(), links: Vec::new(), segs: Vec::new() };
        let mut ids: HashMap<(i32, i32), u32> = HashMap::new();
        for s in segs {
            let e = s.map(|p| {
                *ids.entry((p[0].round() as i32, p[1].round() as i32)).or_insert_with(|| {
                    g.nodes.push(p);
                    g.links.push(Vec::new());
                    g.nodes.len() as u32 - 1
                })
            });
            if e[0] != e[1] {
                g.link(e[0], e[1]);
                g.segs.push(e);
            }
        }
        g.join_gaps(15.0);
        g
    }

    fn link(&mut self, a: u32, b: u32) {
        let d = dist(self.nodes[a as usize], self.nodes[b as usize]);
        self.links[a as usize].push((b, d));
        self.links[b as usize].push((a, d));
    }

    /// Une calles sueltas cuyas puntas quedaron a pocos metros.
    fn join_gaps(&mut self, max: f32) {
        let mut group = vec![u32::MAX; self.nodes.len()];
        for i in 0..self.nodes.len() {
            if group[i] != u32::MAX {
                continue;
            }
            let mut todo = vec![i];
            while let Some(k) = todo.pop() {
                if group[k] == u32::MAX {
                    group[k] = i as u32;
                    todo.extend(self.links[k].iter().map(|l| l.0 as usize));
                }
            }
        }
        let cell = |p: P| ((p[0] / max).floor() as i32, (p[1] / max).floor() as i32);
        let mut grid: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for (i, p) in self.nodes.iter().enumerate() {
            grid.entry(cell(*p)).or_default().push(i as u32);
        }
        let mut add = Vec::new();
        for (i, p) in self.nodes.iter().enumerate() {
            let c = cell(*p);
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for &j in grid.get(&(c.0 + dx, c.1 + dy)).into_iter().flatten() {
                        if j as usize > i && group[i] != group[j as usize] && dist(*p, self.nodes[j as usize]) <= max {
                            add.push((i as u32, j));
                        }
                    }
                }
            }
        }
        for (a, b) in add {
            self.link(a, b);
        }
    }

    fn snap(&self, p: P) -> Option<(P, [u32; 2])> {
        self.segs
            .iter()
            .map(|s| (nearest_on(self.nodes[s[0] as usize], self.nodes[s[1] as usize], p), *s))
            .min_by(|a, b| dist(a.0, p).total_cmp(&dist(b.0, p)))
    }

    /// Camino de `from` a `to`, con las dos puntas incluidas. `None` si no hay calles que los unan.
    pub fn find(&self, from: P, to: P) -> Option<Vec<P>> {
        let (a, sa) = self.snap(from)?;
        let (b, sb) = self.snap(to)?;
        if sa == sb {
            return Some(vec![a, b, to]);
        }
        let mut best = vec![f32::INFINITY; self.nodes.len()];
        let mut prev = vec![u32::MAX; self.nodes.len()];
        let mut heap = BinaryHeap::new();
        let key = |f: f32| (f * 16.0) as u64;
        for s in sa {
            let d = dist(a, self.nodes[s as usize]);
            best[s as usize] = d;
            heap.push(Reverse((key(d + dist(self.nodes[s as usize], b)), s)));
        }
        let (mut goal, mut goal_d) = (u32::MAX, f32::INFINITY);
        while let Some(Reverse((f, n))) = heap.pop() {
            if f > key(goal_d) {
                break;
            }
            let d = best[n as usize];
            if f > key(d + dist(self.nodes[n as usize], b)) + 1 {
                continue;
            }
            if sb.contains(&n) {
                let t = d + dist(self.nodes[n as usize], b);
                if t < goal_d {
                    (goal, goal_d) = (n, t);
                }
            }
            for &(m, w) in &self.links[n as usize] {
                if d + w < best[m as usize] {
                    best[m as usize] = d + w;
                    prev[m as usize] = n;
                    heap.push(Reverse((key(d + w + dist(self.nodes[m as usize], b)), m)));
                }
            }
        }
        if goal == u32::MAX {
            return None;
        }
        let mut out = vec![to, b];
        while goal != u32::MAX {
            out.push(self.nodes[goal as usize]);
            goal = prev[goal as usize];
        }
        out.push(a);
        out.reverse();
        out.dedup_by(|x, y| dist(*x, *y) < 0.5);
        Some(out)
    }
}

/// Lo que falta del camino desde `p`: (camino recortado, metros de `p` al camino).
pub fn remaining(route: &[P], p: P) -> (Vec<P>, f32) {
    let near = route.windows(2).enumerate().map(|(i, w)| (i, nearest_on(w[0], w[1], p))).min_by(|a, b| dist(a.1, p).total_cmp(&dist(b.1, p)));
    let Some((i, q)) = near else {
        return (Vec::new(), f32::INFINITY);
    };
    let mut out = vec![q];
    out.extend_from_slice(&route[i + 1..]);
    (out, dist(q, p))
}

pub fn length(route: &[P]) -> f32 {
    route.windows(2).map(|w| dist(w[0], w[1])).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn va_por_las_calles_y_no_en_linea_recta() {
        // Una U: de (0,0) a (100,0) hay que subir hasta 50; el último tramo está cortado por 5 m
        let g = RoadGraph::new([[[0.0, 0.0], [0.0, 50.0]], [[0.0, 50.0], [100.0, 50.0]], [[100.0, 45.0], [100.0, 0.0]]].into_iter());
        let r = g.find([2.0, 0.0], [100.0, 0.0]).unwrap();
        assert!((length(&r) - 200.0).abs() < 1.0, "{r:?}");
        let (rest, away) = remaining(&r, [50.0, 53.0]);
        assert_eq!(away, 3.0);
        assert!((length(&rest) - 100.0).abs() < 1.0);
    }

    #[test]
    fn cruza_el_mapa_real_rapido() {
        let Some(g) = RoadGraph::load(Path::new("datos")) else { return };
        let t = std::time::Instant::now();
        let r = g.find([-1400.0, 650.0], [-4566.0, -7366.0]).expect("sin camino");
        println!("{} puntos, {:.0} m, {:?}", r.len(), length(&r), t.elapsed());
        assert!(length(&r) > 8000.0);
    }
}
