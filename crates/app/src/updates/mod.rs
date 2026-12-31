//! New versions of Photogon: looking for one, downloading it, and taking its
//! place. Nothing is downloaded or replaced without a click.

mod place;
pub mod release;
mod toast;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use egui::Context;
use photogon_ai::fetch::{self, Failed, Progress};
use serde::{Deserialize, Serialize};

use crate::app::PhotogonApp;
pub use place::Place;
use release::{LATEST, Release, Version};

/// Seconds between two looks that nobody asked for.
const OFTEN: u64 = 20 * 60 * 60;

/// What is remembered about new versions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdatePrefs {
    /// Look once a day when Photogon starts.
    pub on: bool,
    /// When it last looked, in seconds since 1970.
    pub looked: u64,
    /// The version the person did not want to hear of again.
    pub skipped: String,
}

impl Default for UpdatePrefs {
    fn default() -> Self {
        Self {
            on: true,
            looked: 0,
            skipped: String::new(),
        }
    }
}

type Coming<T> = Receiver<Result<T, Failed>>;

#[derive(Default)]
enum Step {
    #[default]
    Nothing,
    /// `asked`: the person wants to know, whatever comes out.
    Looking {
        answer: Coming<String>,
        asked: bool,
    },
    Found(Release),
    Coming {
        release: Release,
        progress: Arc<Progress>,
        end: Coming<PathBuf>,
    },
    Ready {
        release: Release,
        file: PathBuf,
    },
}

/// What is going on with a new version.
#[derive(Default)]
pub struct Updates {
    step: Step,
    /// How this copy can be replaced; `None` leads to the web page instead.
    pub place: Option<Place>,
    /// Another address to ask, for tests.
    pub from: Option<String>,
    /// The message is put away until it is asked for.
    hidden: bool,
    /// The person wants the new version now: it takes over at the end.
    restart: bool,
}

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |d| d.as_secs())
}

impl Updates {
    /// Whoever keeps a picture open keeps this version, too.
    pub(crate) fn stay(&mut self) {
        self.restart = false;
    }
}

impl PhotogonApp {
    /// Looks for a new version when Photogon starts, unless it is switched
    /// off or was done today.
    pub fn begin_updates(&mut self, ctx: &Context) {
        self.updates.place = Place::own();
        if let Some(folder) = self.updates_folder().filter(|f| f.exists()) {
            // The download of the version that runs now.
            let _ = std::fs::remove_dir_all(folder);
        }
        let prefs = &self.settings.updates;
        if prefs.on && now().saturating_sub(prefs.looked) >= OFTEN {
            self.look_for_update(ctx, false);
        }
    }

    fn updates_folder(&self) -> Option<PathBuf> {
        self.config.as_ref().map(|c| c.dir().join("updates"))
    }

    pub(crate) fn look_for_update(&mut self, ctx: &Context, asked: bool) {
        self.updates.hidden = false;
        if !matches!(self.updates.step, Step::Nothing | Step::Found(_)) {
            return;
        }
        let from = self.updates.from.clone();
        let from = from.unwrap_or_else(|| LATEST.to_owned());
        let (sender, answer) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let who = format!("Photogon/{}", Version::own());
            // The program may have been closed; then nobody listens.
            let _ = sender.send(fetch::text(&from, &who));
            ctx.request_repaint();
        });
        self.updates.step = Step::Looking { answer, asked };
        if asked {
            self.status = "Looking for a new version…".into();
        }
    }

    /// Takes what came in.
    pub(crate) fn tend_updates(&mut self, ctx: &Context) {
        match &self.updates.step {
            Step::Looking { answer, asked } => {
                let asked = *asked;
                if let Ok(answer) = answer.try_recv() {
                    self.updates.step = Step::Nothing;
                    self.take_answer(answer, asked);
                }
            }
            Step::Coming { end, .. } => match end.try_recv() {
                Ok(end) => self.take_file(end),
                Err(_) => ctx.request_repaint_after(Duration::from_millis(200)),
            },
            _ => {}
        }
    }

    fn take_answer(&mut self, answer: Result<String, Failed>, asked: bool) {
        let kind = self.updates.place.as_ref().map(Place::kind);
        let found = match answer {
            Ok(text) => release::read(&text, kind),
            Err(e) => {
                if asked {
                    self.notice(format!("Could not look for a new version: {e}."));
                }
                return;
            }
        };
        self.settings.updates.looked = now();
        let own = Version::own();
        let skipped = Version::read(&self.settings.updates.skipped);
        match found {
            Some(r) if r.version > own && (asked || Some(r.version) != skipped) => {
                self.updates.step = Step::Found(r);
            }
            _ if asked => self.notice(format!("Photogon {own} is the newest version.")),
            _ => {}
        }
    }

    fn fetch_update(&mut self, ctx: &Context) {
        let Step::Found(release) = &self.updates.step else {
            return;
        };
        let (Some(package), Some(folder)) = (release.package.clone(), self.updates_folder()) else {
            return;
        };
        let release = release.clone();
        let progress = Arc::new(Progress::default());
        let (sender, end) = channel();
        let (seen, ctx) = (progress.clone(), ctx.clone());
        std::thread::spawn(move || {
            let file = folder.join(&package.name);
            let sure = (package.size, package.print.as_str());
            let made = std::fs::create_dir_all(&folder).map_err(|_| Failed::Disk);
            let done = made.and_then(|()| fetch::file(&package.from, &file, sure, &seen));
            let _ = sender.send(done.map(|()| file));
            ctx.request_repaint();
        });
        self.updates.step = Step::Coming {
            release,
            progress,
            end,
        };
    }

    fn take_file(&mut self, end: Result<PathBuf, Failed>) {
        let Step::Coming { release, .. } = std::mem::take(&mut self.updates.step) else {
            return;
        };
        self.updates.step = match end {
            Ok(file) => Step::Ready { release, file },
            Err(e) => {
                if !matches!(e, Failed::Stopped) {
                    self.notice(format!("The new version was not downloaded: {e}."));
                }
                Step::Found(release)
            }
        };
    }

    /// Ends Photogon, which asks about unsaved work first. The new version
    /// takes over when it really ends.
    fn restart_for_update(&mut self, ctx: &Context) {
        self.updates.restart = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// At the very end: the new version takes the place of this one.
    pub(crate) fn hand_over(&mut self) {
        let Step::Ready { release, file } = &self.updates.step else {
            return;
        };
        let Some(place) = self.updates.place.as_ref().filter(|_| self.updates.restart) else {
            return;
        };
        if let Err(e) = place.take(file) {
            log::error!("version {} could not be put in place: {e}", release.version);
            // The page has it for doing it by hand.
            if let Err(e) = webbrowser::open(release::PAGE) {
                log::error!("no page either: {e}");
            }
        }
    }
}
