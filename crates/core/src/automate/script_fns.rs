//! The functions a script can call.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use rhai::{Engine, EvalAltResult};

use super::{Fonts, Run, Step};
use crate::adjust::Adjustment;
use crate::doc::Document;
use crate::filter::Filter;
use crate::transform::Turn;

pub(super) struct State {
    pub doc: Document,
    pub notes: Vec<String>,
}

type Fail = Box<EvalAltResult>;

/// Everything a registered function needs, cheap to copy into each closure.
#[derive(Clone)]
pub(super) struct Ctx {
    state: Rc<RefCell<State>>,
    fonts: Fonts,
    vars: Rc<BTreeMap<String, String>>,
}

impl Ctx {
    pub fn new(state: &Rc<RefCell<State>>, with: &Run) -> Self {
        Self {
            state: Rc::clone(state),
            fonts: Arc::clone(with.fonts),
            vars: Rc::new(with.vars.clone()),
        }
    }

    fn step(&self, step: Step) -> Result<(), Fail> {
        if matches!(step, Step::Script(_)) {
            return Err("a script cannot run another script".into());
        }
        let run = Run {
            fonts: &self.fonts,
            vars: &self.vars,
            cancel: None,
        };
        let mut state = self.state.borrow_mut();
        let notes = step.run(&mut state.doc, &run)?;
        state.notes.extend(notes);
        Ok(())
    }

    fn adjust(&self, a: Adjustment) -> Result<(), Fail> {
        self.step(Step::Adjust(a))
    }

    fn filter(&self, f: Filter) -> Result<(), Fail> {
        self.step(Step::Filter(f))
    }

    fn size(&self, w: i64, h: i64, fit: bool) -> Result<(), Fail> {
        let side = |v: i64| u32::try_from(v).ok().filter(|v| *v > 0);
        let (Some(width), Some(height)) = (side(w), side(h)) else {
            return Err("sizes must be whole numbers above zero".into());
        };
        self.step(if fit {
            Step::Fit {
                width,
                height,
                enlarge: false,
            }
        } else {
            Step::ImageSize {
                width,
                height,
                method: Default::default(),
                styles: true,
            }
        })
    }

    fn turn(&self, name: &str) -> Result<(), Fail> {
        let turn = match name {
            "clockwise" => Turn::Clockwise,
            "counter" | "counter_clockwise" => Turn::CounterClockwise,
            "half" => Turn::Half,
            "flip_h" | "flip_horizontal" => Turn::FlipHorizontal,
            "flip_v" | "flip_vertical" => Turn::FlipVertical,
            other => {
                return Err(format!(
                    "turn(\"{other}\"): use clockwise, counter, half, flip_h or flip_v"
                )
                .into());
            }
        };
        self.step(Step::Turn(turn))
    }

    fn json(&self, text: &str) -> Result<(), Fail> {
        let step: Step =
            serde_json::from_str(text).map_err(|e| format!("step(): that is not a step ({e})"))?;
        self.step(step)
    }

    fn layer(&self, name: &str) -> Result<crate::LayerId, Fail> {
        let state = self.state.borrow();
        let found = state.doc.layers().find(|l| l.props.name == name);
        found
            .map(|l| l.id)
            .ok_or_else(|| format!("there is no layer called \"{name}\"").into())
    }

    fn set_text(&self, layer: &str, text: &str) -> Result<(), Fail> {
        let id = self.layer(layer)?;
        let mut state = self.state.borrow_mut();
        super::set_text(&mut state.doc, id, text, &self.fonts)?;
        Ok(())
    }

    fn set_visible(&self, layer: &str, visible: bool) -> Result<(), Fail> {
        let id = self.layer(layer)?;
        let mut state = self.state.borrow_mut();
        if let Some(l) = state.doc.layer_mut(id) {
            l.props.visible = visible;
        }
        Ok(())
    }

    fn var(&self, name: &str) -> Result<String, Fail> {
        self.vars
            .get(name)
            .cloned()
            .ok_or_else(|| format!("variable(\"{name}\"): there is no such variable").into())
    }
}

/// Adds the Photogon functions to the engine.
pub(super) fn register(engine: &mut Engine, ctx: &Ctx) {
    let c = ctx.clone();
    engine.register_fn("width", move || i64::from(c.state.borrow().doc.width));
    let c = ctx.clone();
    engine.register_fn("height", move || i64::from(c.state.borrow().doc.height));
    let c = ctx.clone();
    engine.register_fn("layer_count", move || {
        c.state.borrow().doc.layers().count() as i64
    });
    let c = ctx.clone();
    engine.register_fn("resize", move |w: i64, h: i64| c.size(w, h, false));
    let c = ctx.clone();
    engine.register_fn("fit", move |w: i64, h: i64| c.size(w, h, true));
    let c = ctx.clone();
    engine.register_fn("turn", move |name: &str| c.turn(name));
    let c = ctx.clone();
    engine.register_fn("flatten", move || c.step(Step::Flatten));
    let c = ctx.clone();
    engine.register_fn("step", move |json: &str| c.json(json));
    let c = ctx.clone();
    engine.register_fn("brightness_contrast", move |b: i64, k: i64| {
        c.adjust(Adjustment::BrightnessContrast {
            brightness: b.clamp(-150, 150) as i32,
            contrast: k.clamp(-50, 100) as i32,
            legacy: false,
        })
    });
    let c = ctx.clone();
    engine.register_fn("black_white", move || {
        c.adjust(Adjustment::BlackWhite {
            weights: [30, 59, 11],
            others: None,
            tint: None,
        })
    });
    let c = ctx.clone();
    engine.register_fn("hue_saturation", move |h: i64, s: i64, l: i64| {
        c.adjust(Adjustment::HueSaturation {
            hue: h.clamp(-180, 180) as i32,
            saturation: s.clamp(-100, 100) as i32,
            lightness: l.clamp(-100, 100) as i32,
            colorize: false,
            ranges: None,
            limits: None,
        })
    });
    let c = ctx.clone();
    engine.register_fn("blur", move |r: f64| {
        c.filter(Filter::GaussianBlur {
            radius: r.clamp(0.1, 250.0) as f32,
        })
    });
    let c = ctx.clone();
    engine.register_fn("blur", move |r: i64| {
        c.filter(Filter::GaussianBlur {
            radius: (r as f32).clamp(0.1, 250.0),
        })
    });
    let c = ctx.clone();
    engine.register_fn("sharpen", move |a: f64| {
        c.filter(Filter::Sharpen {
            amount: a.clamp(0.0, 500.0) as f32,
        })
    });
    let c = ctx.clone();
    engine.register_fn("sharpen", move |a: i64| {
        c.filter(Filter::Sharpen {
            amount: (a as f32).clamp(0.0, 500.0),
        })
    });
    let c = ctx.clone();
    engine.register_fn("set_text", move |layer: &str, text: &str| {
        c.set_text(layer, text)
    });
    let c = ctx.clone();
    engine.register_fn("set_visible", move |layer: &str, on: bool| {
        c.set_visible(layer, on)
    });
    let c = ctx.clone();
    engine.register_fn("has_variable", move |name: &str| c.vars.contains_key(name));
    let c = ctx.clone();
    engine.register_fn("variable", move |name: &str| c.var(name));
    let c = ctx.clone();
    engine.register_fn("log", move |text: &str| {
        c.state.borrow_mut().notes.push(text.to_owned())
    });
}
