//! The models that are awake. Opening one takes seconds and hundreds of
//! megabytes, so it stays open while it is in use and goes when it rests.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::click::Click;
use crate::fill::Filler;
use crate::subject::Subject;
use crate::{Error, Model, Result, Store};

#[derive(Debug)]
struct Slot<T>(Mutex<Option<(Arc<T>, Instant)>>);

impl<T> Default for Slot<T> {
    fn default() -> Self {
        Self(Mutex::new(None))
    }
}

impl<T> Slot<T> {
    fn get(&self, open: impl FnOnce() -> Result<T>) -> Result<Arc<T>> {
        let mut slot = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let model = match slot.take() {
            Some((model, _)) => model,
            None => Arc::new(open()?),
        };
        *slot = Some((model.clone(), Instant::now()));
        Ok(model)
    }

    /// Lets go of a model nobody has asked for in a while. One that is being
    /// opened is left alone.
    fn rest(&self, after: Duration) {
        if let Ok(mut slot) = self.0.try_lock()
            && slot
                .as_ref()
                .is_some_and(|(_, used)| used.elapsed() >= after)
        {
            *slot = None;
        }
    }
}

#[derive(Debug)]
pub struct Kit {
    pub store: Store,
    subject: Slot<Subject>,
    click: Slot<Click>,
    fill: Slot<Filler>,
}

impl Kit {
    pub fn new(store: Store) -> Self {
        Self {
            store,
            subject: Slot::default(),
            click: Slot::default(),
            fill: Slot::default(),
        }
    }

    pub fn subject(&self) -> Result<Arc<Subject>> {
        self.subject
            .get(|| match &self.store.files(Model::Subject)?[..] {
                [file] => Subject::open(file),
                _ => Err(Error::Missing),
            })
    }

    pub fn click(&self) -> Result<Arc<Click>> {
        self.click
            .get(|| match &self.store.files(Model::Object)?[..] {
                [looker, finder] => Click::open(looker, finder),
                _ => Err(Error::Missing),
            })
    }

    pub fn fill(&self) -> Result<Arc<Filler>> {
        self.fill.get(|| match &self.store.files(Model::Fill)?[..] {
            [file] => Filler::open(file),
            _ => Err(Error::Missing),
        })
    }

    /// Whether any model is open.
    pub fn is_awake(&self) -> bool {
        fn open<T>(slot: &Slot<T>) -> bool {
            slot.0.try_lock().map_or(true, |s| s.is_some())
        }
        open(&self.subject) || open(&self.click) || open(&self.fill)
    }

    /// Lets go of the models that have not been used for this long.
    pub fn rest(&self, after: Duration) {
        self.subject.rest(after);
        self.click.rest(after);
        self.fill.rest(after);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_opens_once_until_it_rests() {
        let slot = Slot::default();
        let one = slot.get(|| Ok(1)).map(|v| *v);
        assert_eq!(one.ok(), Some(1));
        assert_eq!(slot.get(|| Ok(2)).map(|v| *v).ok(), Some(1));
        slot.rest(Duration::from_secs(60));
        assert_eq!(slot.get(|| Ok(2)).map(|v| *v).ok(), Some(1));
        slot.rest(Duration::ZERO);
        assert_eq!(slot.get(|| Ok(2)).map(|v| *v).ok(), Some(2));
        let none: Result<Arc<i32>> = Slot::default().get(|| Err(Error::Missing));
        assert!(matches!(none, Err(Error::Missing)));
    }
}
