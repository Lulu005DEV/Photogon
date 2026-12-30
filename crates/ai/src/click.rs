//! The object under a point or inside a box, by EfficientSAM. A picture is
//! looked at once, which takes a while; every click after that is quick.

use std::path::Path;

use crate::runner::{Block, Runner, load};
use crate::{Error, Map, Picture, Result, graph};

/// The model looks at a square of this many pixels.
const SIDE: usize = 1024;
/// How many points it takes at a time.
const POINTS: usize = 6;
/// Its maps are this wide and high, three of them for each question.
const MAP: usize = 256;

#[derive(Debug)]
pub struct Click {
    looker: Runner,
    finder: Runner,
}

/// What the model remembers of a picture.
#[derive(Debug)]
pub struct Seen {
    w: usize,
    h: usize,
    memory: Block,
}

impl Seen {
    /// Width and height of the picture.
    pub(crate) fn size(&self) -> (f32, f32) {
        (self.w as f32, self.h as f32)
    }
}

/// Where to look for an object, in pixels of the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hint {
    On(f32, f32),
    Off(f32, f32),
    /// Left, top, right and bottom.
    Box([f32; 4]),
}

/// An object that was found.
#[derive(Clone, Debug)]
pub struct Found {
    /// More than half is the object.
    pub map: Map,
    /// How sure the model is, from 0 to 1.
    pub sure: f32,
}

impl Click {
    /// `looker` and `finder` are the two files of the model.
    pub fn open(looker: &Path, finder: &Path) -> Result<Self> {
        let looker = Runner::new(load(looker)?, &[&[1, 3, SIDE, SIDE]])?;
        let mut network = load(finder)?;
        // The first output is the map made large, which is done here instead.
        if let Some(g) = &mut network.graph
            && g.output.len() == 3
        {
            g.output.remove(0);
            graph::prune(g);
            // The points are given in the square's own pixels already.
            let size = "orig_im_size";
            g.input.retain(|i| i.name != size);
            g.initializer.push(graph::whole(size, &[SIDE as i64; 2]));
        }
        let (points, kinds) = ([1, 1, POINTS, 2], [1, 1, POINTS]);
        let memory = [1, MAP, SIDE / 16, SIDE / 16];
        let finder = Runner::new(network, &[&memory, &points, &kinds])?;
        Ok(Self { looker, finder })
    }

    pub fn look(&self, picture: &Picture) -> Result<Seen> {
        let input = picture.resized(SIDE, SIDE).planes(|v, _| v.clamp(0.0, 1.0));
        let out = self
            .looker
            .run(vec![Block::new(&[1, 3, SIDE, SIDE], input)])?;
        Ok(Seen {
            w: picture.w,
            h: picture.h,
            memory: out.into_iter().next().ok_or(Error::Damaged)?,
        })
    }

    /// The object that the hints point at, as large as the picture.
    pub fn find(&self, seen: &Seen, hints: &[Hint]) -> Result<Found> {
        let all = self.all(seen, hints)?.into_iter();
        let best = all.max_by(|a, b| a.sure.total_cmp(&b.sure));
        let mut best = best.ok_or(Error::Damaged)?;
        best.map = best.map.resized(seen.w, seen.h);
        Ok(best)
    }

    /// Everything the hints can mean, from a part to the whole, in the small
    /// size the model gives.
    pub fn all(&self, seen: &Seen, hints: &[Hint]) -> Result<Vec<Found>> {
        let (places, kinds) = points(hints, (seen.w, seen.h));
        let input = vec![
            seen.memory.clone(),
            Block::new(&[1, 1, POINTS, 2], places),
            Block::new(&[1, 1, POINTS], kinds),
        ];
        let out = self.finder.run(input)?;
        let [sure, maps] = &out[..] else {
            return Err(Error::Damaged);
        };
        if maps.data.len() != sure.data.len() * MAP * MAP || sure.data.is_empty() {
            return Err(Error::Damaged);
        }
        let share = |v: &f32| 1.0 / (1.0 + (-v).exp());
        let one = |(sure, map): (&f32, &[f32])| Found {
            map: Map {
                w: MAP,
                h: MAP,
                data: map.iter().map(share).collect(),
            },
            sure: sure.clamp(0.0, 1.0),
        };
        Ok(sure
            .data
            .iter()
            .zip(maps.data.chunks(MAP * MAP))
            .map(one)
            .collect())
    }
}

/// Places and kinds as the model takes them; empty places are -1.
fn points(hints: &[Hint], (w, h): (usize, usize)) -> (Vec<f32>, Vec<f32>) {
    let mut all: Vec<([f32; 2], f32)> = Vec::new();
    for hint in hints {
        match *hint {
            Hint::On(x, y) => all.push(([x, y], 1.0)),
            Hint::Off(x, y) => all.push(([x, y], 0.0)),
            Hint::Box([x0, y0, x1, y1]) => {
                all.push(([x0, y0], 2.0));
                all.push(([x1, y1], 3.0));
            }
        }
    }
    // The newest clicks count when there are too many.
    let skip = all.len().saturating_sub(POINTS);
    let mut places = vec![-1.0; POINTS * 2];
    let mut kinds = vec![-1.0; POINTS];
    for (i, ([x, y], kind)) in all.into_iter().skip(skip).enumerate() {
        places[2 * i] = x * SIDE as f32 / w as f32;
        places[2 * i + 1] = y * SIDE as f32 / h as f32;
        kinds[i] = kind;
    }
    (places, kinds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_becomes_two_points_and_the_rest_is_empty() {
        let (places, kinds) = points(&[Hint::Box([10.0, 20.0, 50.0, 100.0])], (100, 200));
        assert_eq!(&places[..4], &[102.4, 102.4, 512.0, 512.0]);
        assert!(places[4..].iter().all(|v| *v == -1.0));
        assert_eq!(kinds, [2.0, 3.0, -1.0, -1.0, -1.0, -1.0]);
    }

    #[test]
    fn only_the_newest_clicks_count() {
        let all: Vec<Hint> = (0..9).map(|i| Hint::On(i as f32, 0.0)).collect();
        let (places, kinds) = points(&all, (SIDE, SIDE));
        assert_eq!(places[0], 3.0);
        assert!(kinds.iter().all(|k| *k == 1.0));
    }
}
