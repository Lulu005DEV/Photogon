//! Maximum flow (Dinic) on a graph of arc pairs; its minimum cut is the
//! segmentation GrabCut asks for.

const NONE: u32 = u32::MAX;
const EPS: f64 = 1e-9;

pub struct Graph {
    head: Vec<u32>,
    next: Vec<u32>,
    to: Vec<u32>,
    cap: Vec<f64>,
}

impl Graph {
    pub fn new(nodes: usize) -> Self {
        Self {
            head: vec![NONE; nodes],
            next: Vec::new(),
            to: Vec::new(),
            cap: Vec::new(),
        }
    }

    /// Adds `u -> v` with capacity `forward` and `v -> u` with `backward`.
    pub fn add_edge(&mut self, u: usize, v: usize, forward: f64, backward: f64) {
        for (from, to, cap) in [(u, v, forward), (v, u, backward)] {
            self.next.push(self.head[from]);
            self.head[from] = self.to.len() as u32;
            self.to.push(to as u32);
            self.cap.push(cap);
        }
    }

    fn levels(&self, s: usize, t: usize) -> Option<Vec<i32>> {
        let mut level = vec![-1; self.head.len()];
        level[s] = 0;
        let mut queue = std::collections::VecDeque::from([s]);
        while let Some(u) = queue.pop_front() {
            let mut e = self.head[u];
            while e != NONE {
                let v = self.to[e as usize] as usize;
                if self.cap[e as usize] > EPS && level[v] < 0 {
                    level[v] = level[u] + 1;
                    queue.push_back(v);
                }
                e = self.next[e as usize];
            }
        }
        (level[t] >= 0).then_some(level)
    }

    /// Pushes flow until no path is left. Returns the flow.
    pub fn max_flow(&mut self, s: usize, t: usize) -> f64 {
        let mut total = 0.0;
        while let Some(mut level) = self.levels(s, t) {
            let mut at = self.head.clone();
            let mut path: Vec<usize> = Vec::new();
            let mut u = s;
            loop {
                if u == t {
                    let push = path.iter().map(|&e| self.cap[e]).fold(f64::MAX, f64::min);
                    total += push;
                    let mut first_full = None;
                    for (k, &e) in path.iter().enumerate() {
                        self.cap[e] -= push;
                        self.cap[e ^ 1] += push;
                        if first_full.is_none() && self.cap[e] <= EPS {
                            first_full = Some(k);
                        }
                    }
                    let k = first_full.unwrap_or(0);
                    u = self.to[path[k] ^ 1] as usize;
                    path.truncate(k);
                    continue;
                }
                while at[u] != NONE {
                    let e = at[u] as usize;
                    let v = self.to[e] as usize;
                    if self.cap[e] > EPS && level[v] == level[u] + 1 {
                        break;
                    }
                    at[u] = self.next[e];
                }
                if at[u] != NONE {
                    let e = at[u] as usize;
                    path.push(e);
                    u = self.to[e] as usize;
                } else if u == s {
                    break;
                } else {
                    level[u] = -1;
                    let e = path.pop().unwrap_or(0);
                    u = self.to[e ^ 1] as usize;
                }
            }
        }
        total
    }

    /// The nodes still reachable from `s` once the flow is maximal.
    pub fn source_side(&self, s: usize) -> Vec<bool> {
        let mut seen = vec![false; self.head.len()];
        seen[s] = true;
        let mut stack = vec![s];
        while let Some(u) = stack.pop() {
            let mut e = self.head[u];
            while e != NONE {
                let v = self.to[e as usize] as usize;
                if self.cap[e as usize] > EPS && !seen[v] {
                    seen[v] = true;
                    stack.push(v);
                }
                e = self.next[e as usize];
            }
        }
        seen
    }
}
