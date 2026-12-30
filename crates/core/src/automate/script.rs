//! Photogon scripts, in the Rhai language. A script gets the open picture and a
//! short list of functions (see `script_fns`) and nothing else: it cannot read
//! or write files, start programs or reach the network, and it is stopped if it
//! runs for too long or the person cancels.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use rhai::{Dynamic, Engine, EvalAltResult};

use super::Run;
use super::script_fns::{Ctx, State, register};
use crate::doc::Document;

/// Operations a script may run, calls of Photogon functions included.
const MAX_OPERATIONS: u64 = 20_000_000;
/// The longest a script may run.
const MAX_TIME: Duration = Duration::from_secs(120);

fn engine() -> Engine {
    let mut engine = Engine::new();
    engine.set_max_operations(MAX_OPERATIONS);
    engine.set_max_call_levels(32);
    engine.set_max_expr_depths(64, 32);
    engine.set_max_string_size(1 << 20);
    engine.set_max_array_size(100_000);
    engine.set_max_map_size(10_000);
    // `import` would read other script files from disk.
    engine.set_module_resolver(rhai::module_resolvers::DummyModuleResolver::new());
    engine.disable_symbol("eval");
    engine
}

/// Looks for mistakes in a script without running it.
pub fn check_script(source: &str) -> Result<(), String> {
    engine()
        .compile(source)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Runs a script on `doc`. If the script fails, `doc` is left as it was.
/// Whatever the script logs comes back as notes.
pub fn run_script(source: &str, doc: &mut Document, with: &Run) -> Result<Vec<String>, String> {
    let state = Rc::new(RefCell::new(State {
        doc: doc.clone(),
        notes: Vec::new(),
    }));
    let ctx = Ctx::new(&state, with);
    let mut engine = engine();
    register(&mut engine, &ctx);
    let notes = Rc::clone(&state);
    engine.on_print(move |text| notes.borrow_mut().notes.push(text.to_owned()));
    let started = Instant::now();
    let cancel = with.cancel.clone();
    engine.on_progress(move |ops| {
        let stop = ops % 512 == 0
            && (started.elapsed() > MAX_TIME
                || cancel.as_ref().is_some_and(|c| c.load(Ordering::Relaxed)));
        stop.then_some(Dynamic::UNIT)
    });
    let result = engine.run(source);
    drop(engine);
    drop(ctx);
    let state = Rc::try_unwrap(state)
        .map_err(|_| "the script's state was still in use".to_owned())?
        .into_inner();
    result.map_err(|e| match *e {
        EvalAltResult::ErrorTerminated(..) => {
            "the script was stopped, because it was cancelled or ran too long".to_owned()
        }
        _ => e.to_string(),
    })?;
    *doc = state.doc;
    Ok(state.notes)
}
