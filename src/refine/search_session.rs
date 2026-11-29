// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Pose searches kept between calls, so that a worker can run one a few moves at a time and look
//! at its messages in between. A stopped search keeps the poses it found.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use serde::Serialize;

use crate::refine::search::{Ranked, Search, SearchEvent, SearchOptions, Target};
use crate::refine::session::load;

/// Searches kept at once; the oldest goes first.
pub const MAX_SEARCHES: usize = 4;

struct Job {
    search: RefCell<Search>,
    seed: u64,
    running: Cell<bool>,
    cancel: Cell<bool>,
}

type Searches = Vec<(u32, Rc<Job>)>;

thread_local! {
    /// (next handle, [(handle, search)] with the newest last).
    static SEARCHES: RefCell<(u32, Searches)> = const { RefCell::new((1, Vec::new())) };
}

fn job(handle: u32) -> Result<Rc<Job>, String> {
    SEARCHES
        .with(|s| s.borrow().1.iter().find(|(h, _)| *h == handle).map(|(_, j)| j.clone()))
        .ok_or_else(|| format!("unknown search handle {handle}"))
}

/// Keep a search for the guests `targets` of a project JSON with its pattern in
/// `histogram.data.points`.
pub fn create(project_json: &str, targets: &[Target], options: SearchOptions) -> Result<u32, String> {
    let (project, obs) = load(project_json)?;
    let seed = options.seed;
    let search = Search::new(&project, &obs, targets, options)?;
    let job = Job { search: RefCell::new(search), seed, running: Cell::new(false), cancel: Cell::new(false) };
    Ok(SEARCHES.with(|store| {
        let mut store = store.borrow_mut();
        let handle = store.0;
        store.0 = store.0.wrapping_add(1).max(1);
        if store.1.len() >= MAX_SEARCHES {
            store.1.remove(0);
        }
        store.1.push((handle, Rc::new(job)));
        handle
    }))
}

/// Where a search stands after a call of [`advance`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct State {
    pub done: usize,
    pub of: usize,
    pub finished: bool,
    pub best_rwp: Option<f64>,
}

/// Up to `moves` moves of a search (0: to its end), with the events of [`Search::run`]. `progress`
/// may call [`cancel`], which ends the call at that event; its error ends the call too.
pub fn advance(handle: u32, moves: usize, progress: &mut dyn FnMut(&SearchEvent) -> Result<(), String>) -> Result<State, String> {
    let job = job(handle)?;
    if job.running.replace(true) {
        return Err(format!("search {handle} is already running"));
    }
    job.cancel.set(false);
    let mut failed = None;
    let out = {
        let mut search = job.search.borrow_mut();
        let limit = if moves == 0 { usize::MAX } else { moves };
        search
            .advance(limit, &mut |e| {
                failed = progress(e).err();
                failed.is_none() && !job.cancel.get()
            })
            .map(|_| State { done: search.done(), of: search.total(), finished: search.done() >= search.total(), best_rwp: search.best_rwp() })
    };
    job.running.set(false);
    match failed {
        Some(e) => Err(e),
        None => out,
    }
}

/// Ask a running search to stop at its next event.
pub fn cancel(handle: u32) -> Result<(), String> {
    job(handle)?.cancel.set(true);
    Ok(())
}

/// What a search has found so far.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Found {
    /// Distinct poses, best first.
    pub ranked: Vec<Ranked>,
    pub done: usize,
    pub of: usize,
    pub seed: u64,
}

pub fn result(handle: u32) -> Result<Found, String> {
    let job = job(handle)?;
    if job.running.get() {
        return Err(format!("search {handle} is running"));
    }
    let search = job.search.borrow();
    Ok(Found { ranked: search.ranked(), done: search.done(), of: search.total(), seed: job.seed })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::refine::model::Project;

    fn text(name: &str) -> String {
        std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/golden/guests").join(name)).unwrap()
    }

    fn project() -> String {
        let mut v: serde_json::Value = serde_json::from_str(&text("a_truth.json")).unwrap();
        let d = crate::expdata::parse(&text("a_data.csv")).unwrap();
        v["histogram"]["data"]["points"] = serde_json::json!({ "two_theta": d.two_theta, "intensity": d.intensity, "sigma": d.sigma });
        v.to_string()
    }

    fn targets() -> Vec<Target> {
        vec![Target { phase: "sI".into(), guest: "R22".into(), cage: "LC".into() }]
    }

    fn options() -> SearchOptions {
        SearchOptions { seed: 11, steps: 60, restarts: 2, ..SearchOptions::default() }
    }

    #[test]
    fn chunks_give_the_list_of_one_run() {
        let json = project();
        let (p, obs) = load(&json).unwrap();
        let whole = Search::new(&p, &obs, &targets(), options()).unwrap().run(&mut |_| true).unwrap();
        println!("seed 11, 2 x 60 moves: best Rwp {:.12}", whole[0].rwp);

        let h = create(&json, &targets(), options()).unwrap();
        let mut steps = Vec::new();
        let mut calls = 0;
        loop {
            let s = advance(h, 10, &mut |e| {
                if let SearchEvent::Step { done, .. } = e {
                    steps.push(*done);
                }
                Ok(())
            })
            .unwrap();
            calls += 1;
            assert_eq!(s.done, 10 * calls);
            if s.finished {
                break;
            }
        }
        assert_eq!(calls, 12);
        assert_eq!(steps, (1..=12).map(|k| 10 * k).collect::<Vec<_>>());
        let found = result(h).unwrap();
        assert_eq!(found.ranked, whole);
        assert_eq!((found.done, found.of, found.seed), (120, 120, 11));
        assert_eq!(Project::from_json(&json).unwrap().phases[0].atoms, p.phases[0].atoms);
    }

    #[test]
    fn a_running_search_is_not_run_again_and_a_stop_keeps_its_best() {
        let h = create(&project(), &targets(), options()).unwrap();
        let mut second = String::new();
        let s = advance(h, 0, &mut |e| {
            if matches!(e, SearchEvent::Step { done: 30, .. }) {
                second = advance(h, 1, &mut |_| Ok(())).unwrap_err();
                assert!(result(h).unwrap_err().contains("is running"));
                cancel(h).unwrap();
            }
            Ok(())
        })
        .unwrap();
        assert!(second.contains("already running"), "{second}");
        assert_eq!((s.done, s.finished), (30, false));
        let found = result(h).unwrap();
        assert_eq!(found.ranked[0].rwp, s.best_rwp.unwrap());
        // The same search goes on from where it stopped.
        assert!(advance(h, 0, &mut |_| Ok(())).unwrap().finished);

        let g = create(&project(), &targets(), options()).unwrap();
        assert_eq!(advance(g, 0, &mut |_| Err("stop here".into())).unwrap_err(), "stop here");
        assert!(advance(g, 5, &mut |_| Ok(())).is_ok(), "ready again after an error");
    }

    #[test]
    fn unknown_handles_and_guests_are_named() {
        assert!(advance(4242, 1, &mut |_| Ok(())).unwrap_err().contains("4242"));
        assert!(result(4242).unwrap_err().contains("4242"));
        let bad = vec![Target { phase: "sI".into(), guest: "CO2".into(), cage: "LC".into() }];
        assert!(create(&project(), &bad, options()).unwrap_err().contains("CO2"));
        let mut v: serde_json::Value = serde_json::from_str(&text("a_truth.json")).unwrap();
        v["histogram"]["data"] = serde_json::json!({});
        assert!(create(&v.to_string(), &targets(), options()).unwrap_err().contains("points"));
    }
}
