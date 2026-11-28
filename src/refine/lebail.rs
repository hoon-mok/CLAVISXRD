// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
// The cycle follows GSAS-II 5.10.3 `GSASIIstrMain.DoLeBail` and `GSASIIstrMath.GetFobsSq`
// (UChicago Argonne, LLC; see NOTICE).

//! Le Bail intensity extraction: reflection intensities taken from the pattern instead of from a
//! structure, so that cell, profile and background can be judged without one.

use crate::refine::forward::Forward;
use crate::refine::lsq::{agreement, refine_in, Agreement, Controls, Cycle, Fit, Observed};
use crate::refine::model::Project;
use crate::refine::params::ParamId;

/// A forward model whose phases all carry extracted intensities.
pub struct LeBail {
    pub fwd: Forward,
}

impl LeBail {
    /// Start from the intensities of the structures as they are (phases without atoms from 1), as
    /// `DoLeBail` does on a reflection list that a Rietveld calculation left behind.
    pub fn start(project: &Project, obs: &Observed) -> Result<Self, String> {
        let mut fwd = Forward::new(project, obs.x.clone())?;
        for i in 0..project.phases.len() {
            let f2 = fwd.intensities(project, i)?;
            fwd.fix_intensities(i, Some(f2))?;
        }
        Ok(Self { fwd })
    }

    /// `cycles` extractions. The agreement returned is that of the last pattern calculated, which
    /// used the intensities of the extraction before it: GSAS-II reports the same number.
    pub fn extract(&mut self, project: &Project, obs: &Observed, cycles: usize) -> Result<Agreement, String> {
        let mut last = agreement(&mut self.fwd, project, obs)?;
        for n in 0..cycles {
            if n > 0 {
                last = agreement(&mut self.fwd, project, obs)?;
            }
            for (i, f2) in self.fwd.extract(project, &obs.y)?.into_iter().enumerate() {
                self.fwd.fix_intensities(i, Some(f2))?;
            }
        }
        Ok(last)
    }

    /// Agreement with the intensities held now.
    pub fn agreement(&mut self, project: &Project, obs: &Observed) -> Result<Agreement, String> {
        agreement(&mut self.fwd, project, obs)
    }

    /// Least squares on `vary` with the intensities held. Parameters of the structures have no
    /// effect in this mode and are refused.
    pub fn refine(
        &mut self,
        project: &mut Project,
        obs: &Observed,
        vary: &[ParamId],
        c: &Controls,
        on_cycle: &mut dyn FnMut(&Cycle) -> bool,
    ) -> Result<Fit, String> {
        if let Some(id) = vary.iter().find(|id| structural(**id)) {
            return Err(format!("{}: a structure parameter cannot be refined in a Le Bail fit", id.name()));
        }
        refine_in(&mut self.fwd, project, obs, vary, c, on_cycle)
    }

    /// Each phase's share of the extracted Bragg intensity: the area of its calculated pattern
    /// over the area of all of them. A phase below a few percent cannot carry its own profile.
    pub fn shares(&mut self, project: &Project) -> Result<Vec<f64>, String> {
        let parts = self.fwd.evaluate(project, &mut [])?;
        let sums: Vec<f64> = parts.phases.iter().map(|y| y.iter().sum::<f64>().max(0.0)).collect();
        let total: f64 = sums.iter().sum();
        Ok(sums.into_iter().map(|s| if total > 0.0 { s / total } else { 0.0 }).collect())
    }
}

fn structural(id: ParamId) -> bool {
    matches!(
        id,
        ParamId::Pos(..) | ParamId::Frac(..) | ParamId::Uiso(..) | ParamId::Uij(..) | ParamId::RbOrigin(..) | ParamId::RbRot(..)
    )
}
