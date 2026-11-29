// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Series kept between calls, so that a worker can run one frame at a time, look at its messages
//! in between and hand the state to the page after every frame.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use serde::Serialize;

use crate::refine::model::Project;
use crate::refine::recipe::Progress;
use crate::refine::series::{Frame, Row, Series, SeriesOptions, SeriesState};
use crate::refine::session::{self, Event, FitResult, MAX_POINTS};

/// Series kept at once; the oldest goes first.
pub const MAX_SERIES: usize = 4;
/// Largest number of patterns in one series.
pub const MAX_FRAMES: usize = 5000;

struct Job {
    series: RefCell<Series>,
    running: Cell<bool>,
    cancel: Cell<bool>,
}

type Kept = Vec<(u32, Rc<Job>)>;

thread_local! {
    /// (next handle, [(handle, series)] with the newest last).
    static SERIES: RefCell<(u32, Kept)> = const { RefCell::new((1, Vec::new())) };
}

fn job(handle: u32) -> Result<Rc<Job>, String> {
    SERIES.with(|s| s.borrow().1.iter().find(|(h, _)| *h == handle).map(|(_, j)| j.clone())).ok_or_else(|| format!("unknown series handle {handle}"))
}

fn keep(series: Series) -> u32 {
    let job = Job { series: RefCell::new(series), running: Cell::new(false), cancel: Cell::new(false) };
    SERIES.with(|store| {
        let mut store = store.borrow_mut();
        let handle = store.0;
        store.0 = store.0.wrapping_add(1).max(1);
        if store.1.len() >= MAX_SERIES {
            store.1.remove(0);
        }
        store.1.push((handle, Rc::new(job)));
        handle
    })
}

/// The template of a project JSON: checked as a fit's project, without a pattern of its own.
fn template(project_json: &str) -> Result<Project, String> {
    let mut p = session::project(project_json)?;
    p.histogram.data.points = None;
    Ok(p)
}

fn sized(frames: &[Frame]) -> Result<(), String> {
    if frames.len() > MAX_FRAMES {
        return Err(format!("{} patterns; a series takes at most {MAX_FRAMES}", frames.len()));
    }
    match frames.iter().enumerate().find(|(_, f)| f.x.len() > MAX_POINTS) {
        Some((i, f)) => Err(format!("pattern {} ({}) has {} points; at most {MAX_POINTS} can be fitted", i + 1, f.name, f.x.len())),
        None => Ok(()),
    }
}

/// Keep a new series of `frames` on the project of `template_json`.
pub fn create(template_json: &str, frames: Vec<Frame>, options: SeriesOptions) -> Result<u32, String> {
    sized(&frames)?;
    Ok(keep(Series::new(template(template_json)?, frames, options)?))
}

/// Keep a series that goes on from the state JSON of an earlier one.
pub fn resume(state_json: &str, template_json: &str, frames: Vec<Frame>) -> Result<u32, String> {
    sized(&frames)?;
    let state: SeriesState = serde_json::from_str(state_json).map_err(|e| format!("series state: {e}"))?;
    Ok(keep(Series::resume(state, template(template_json)?, frames)?))
}

/// What one call of [`advance`] did.
#[derive(Debug, Clone, Serialize)]
pub struct Step {
    /// The frame's row; absent when the call was stopped inside the frame or nothing was left.
    pub row: Option<Row>,
    /// The frame's fit; absent for a failed frame.
    pub result: Option<Box<FitResult>>,
    pub done: usize,
    pub of: usize,
    pub finished: bool,
}

/// Refine the next frame of a series, with the stage events of its routine. `progress` may call
/// [`cancel`], which stops the frame without a row so that it runs again; its error ends the
/// call too.
pub fn advance(handle: u32, progress: &mut dyn FnMut(Event) -> Result<(), String>) -> Result<Step, String> {
    let job = job(handle)?;
    if job.running.replace(true) {
        return Err(format!("series {handle} is already running"));
    }
    job.cancel.set(false);
    let mut failed = None;
    let mut series = job.series.borrow_mut();
    let out = series.advance_fitted(&mut |p| {
        if failed.is_none() && !matches!(p, Progress::Kept(_)) {
            failed = progress(p.into()).err();
        }
        failed.is_none() && !job.cancel.get()
    });
    job.running.set(false);
    if let Some(e) = failed {
        return Err(e);
    }
    let (done, of) = (series.state().rows.len(), series.total());
    let (row, fitted) = match out {
        Some((row, fitted)) => (Some(row), fitted),
        None => (None, None),
    };
    let result = fitted.and_then(|f| session::build(&f.project, &f.run, &f.obs, Some(f.checked)).ok()).map(Box::new);
    Ok(Step { row, result, done, of, finished: done >= of })
}

/// Ask a running series to stop inside its frame.
pub fn cancel(handle: u32) -> Result<(), String> {
    job(handle)?.cancel.set(true);
    Ok(())
}

/// Forget a series its caller is done with; the store keeps the others.
pub fn free(handle: u32) -> Result<(), String> {
    idle(handle, |_| ())?;
    SERIES.with(|s| s.borrow_mut().1.retain(|(h, _)| *h != handle));
    Ok(())
}

fn idle<T>(handle: u32, read: impl FnOnce(&mut Series) -> T) -> Result<T, String> {
    let job = job(handle)?;
    if job.running.get() {
        return Err(format!("series {handle} is running"));
    }
    let mut series = job.series.borrow_mut();
    Ok(read(&mut series))
}

/// The seconds frame `index` took, from the caller's clock.
pub fn stamp(handle: u32, index: usize, seconds: f64) -> Result<(), String> {
    idle(handle, |s| s.stamp(index, seconds))
}

/// The state as JSON, for [`resume`].
pub fn state(handle: u32) -> Result<String, String> {
    idle(handle, |s| serde_json::to_string(s.state()).map_err(|e| format!("series state: {e}")))?
}

pub fn csv(handle: u32) -> Result<String, String> {
    idle(handle, |s| s.csv())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn file(name: &str) -> String {
        std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/golden/robust").join(name)).unwrap()
    }

    /// Three frames: the golden pattern, every second point, at three intensities.
    fn frames() -> Vec<Frame> {
        let d = crate::expdata::parse(&file("data.csv")).unwrap();
        let half = |v: &[f64]| -> Vec<f64> { v.iter().copied().step_by(2).collect() };
        [1.0, 0.8, 1.25]
            .iter()
            .enumerate()
            .map(|(k, f)| Frame { name: format!("f{}", k + 1), time: Some(k as f64), x: half(&d.two_theta), y: half(&d.intensity).iter().map(|y| y * f).collect(), sigma: Vec::new() })
            .collect()
    }

    fn quiet(handle: u32) -> Step {
        advance(handle, &mut |_| Ok(())).unwrap()
    }

    #[test]
    fn series_session_runs_stops_and_resumes() {
        let template = file("truth.json");
        let whole = create(&template, frames(), SeriesOptions::default()).unwrap();
        let mut rows = Vec::new();
        let mut events = 0;
        loop {
            let step = advance(whole, &mut |_| {
                events += 1;
                Ok(())
            })
            .unwrap();
            let Some(row) = step.row else { break };
            let fit = step.result.expect("a fitted frame has its result");
            assert_eq!((Some(fit.rwp), fit.curves.y_calc.len()), (row.rwp, fit.nobs));
            assert!(fit.checked.is_some() && fit.project.histogram.data.points.is_none());
            assert_eq!((step.done, step.of, step.finished), (row.index + 1, 3, row.index == 2));
            rows.push(row);
        }
        println!("{} rows, {events} events, Rwp {:?}", rows.len(), rows.iter().map(|r| r.rwp.unwrap()).collect::<Vec<_>>());
        assert!(rows.len() == 3 && events > 30);
        stamp(whole, 0, 2.5).unwrap();
        assert!(csv(whole).unwrap().lines().nth(1).unwrap().contains(",2.5,"));

        // One frame, the state out, a new series from it: the same rows.
        let first = create(&template, frames(), SeriesOptions::default()).unwrap();
        assert_eq!(quiet(first).row.as_ref(), Some(&rows[0]));
        // A stop inside the second frame leaves no row; an error of the callback ends the call.
        let mut inside = String::new();
        let stopped = advance(first, &mut |e| {
            if matches!(e, Event::Stage { .. }) {
                inside = advance(first, &mut |_| Ok(())).unwrap_err();
                assert!(state(first).unwrap_err().contains("is running"));
                cancel(first).unwrap();
            }
            Ok(())
        })
        .unwrap();
        assert!(inside.contains("already running"), "{inside}");
        assert!(stopped.row.is_none() && stopped.result.is_none());
        assert_eq!((stopped.done, stopped.finished), (1, false));
        assert_eq!(advance(first, &mut |_| Err("stop here".into())).unwrap_err(), "stop here");
        let saved = state(first).unwrap();
        let again = resume(&saved, &template, frames()).unwrap();
        assert_eq!(quiet(again).row.as_ref(), Some(&rows[1]));
        assert_eq!(quiet(again).row.as_ref(), Some(&rows[2]));
        let end = quiet(again);
        assert!(end.row.is_none() && end.finished);
        stamp(again, 0, 2.5).unwrap();
        assert_eq!(csv(again).unwrap(), csv(whole).unwrap());

        // The template may come with a pattern of its own: it is not part of the series.
        let mut with_points: serde_json::Value = serde_json::from_str(&template).unwrap();
        with_points["histogram"]["data"]["points"] = serde_json::json!({ "two_theta": [10.0, 10.02], "intensity": [5.0, 6.0] });
        assert!(resume(&saved, &with_points.to_string(), frames()).is_ok());
    }

    #[test]
    fn series_session_names_what_it_refuses() {
        let template = file("truth.json");
        let errors = [
            advance(4242, &mut |_| Ok(())).map(drop).unwrap_err(),
            state(4242).unwrap_err(),
            create(&template, Vec::new(), SeriesOptions::default()).unwrap_err(),
            create("{", frames(), SeriesOptions::default()).unwrap_err(),
            resume("{\"rows\": 3}", &template, frames()).unwrap_err(),
            create(&template, vec![Frame { name: "big".into(), time: None, x: vec![1.0; MAX_POINTS + 1], y: Vec::new(), sigma: Vec::new() }], SeriesOptions::default()).unwrap_err(),
        ];
        println!("{errors:#?}");
        assert!(errors[0].contains("unknown series handle 4242") && errors[1].contains("4242"));
        assert!(errors[2].contains("at least one pattern"));
        assert!(errors[3].starts_with("project JSON:"));
        assert!(errors[4].starts_with("series state:"));
        assert!(errors[5].contains("pattern 1 (big) has 200001 points"));
        let mut other = frames();
        other[2].y[5] += 1.0;
        let h = create(&template, frames(), SeriesOptions::default()).unwrap();
        let saved = state(h).unwrap();
        assert_eq!(resume(&saved, &template, other).unwrap_err(), "pattern 3 (f3) is not the one this series was started with");
        // The fifth series takes the place of the first.
        let handles: Vec<u32> = (0..MAX_SERIES).map(|_| create(&template, frames(), SeriesOptions::default()).unwrap()).collect();
        assert!(state(h).unwrap_err().contains("unknown series handle"));
        assert!(handles.iter().all(|k| state(*k).is_ok()));
        // A series its caller is done with gives its patterns back.
        free(handles[0]).unwrap();
        assert!(state(handles[0]).unwrap_err().contains("unknown series handle"));
        assert!(free(handles[0]).unwrap_err().contains("unknown series handle"));
        assert!(state(handles[1]).is_ok());
    }
}
