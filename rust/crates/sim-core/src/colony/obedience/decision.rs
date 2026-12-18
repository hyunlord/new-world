//! Assignment-local decision cache. The caller owns admission, interruptions and persistence.
use super::{Band, Evaluation, Inputs, Model};
use serde::{Deserialize, Serialize};

/// One person's decision for one assignment; never share it across different orders.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldDecision {
    inputs: Inputs,
    evaluation: Evaluation,
    held_until: u64,
    ready_at: u64,
}
impl HeldDecision {
    /// Evaluate a newly feasible assignment and start its delay/acceptance timer.
    pub fn new(model: &Model, inputs: Inputs, tick: u64) -> Result<Self, &'static str> {
        let evaluation = model.evaluate(inputs)?;
        let ready_at = tick.saturating_add(evaluation.delay_ticks);
        let held_until = if evaluation.band == Band::Accept {
            tick.saturating_add(model.0.hold_ticks)
        } else {
            tick
        };
        Ok(Self {
            inputs,
            evaluation,
            held_until,
            ready_at,
        })
    }
    /// Exact inputs retained with this decision, for read-only counterfactual explanations.
    pub fn inputs(&self) -> Inputs {
        self.inputs
    }
    /// Current decision, including the exact inputs' terms (not today's unevaluated terms).
    pub fn evaluation(&self) -> &Evaluation {
        &self.evaluation
    }
    /// Schedule a refresh with the latest inputs at this tick if inputs changed during a hold.
    /// The caller needs no per-tick polling; a threat/critical need can interrupt earlier.
    pub fn held_until(&self) -> u64 {
        self.held_until
    }
    /// Active work reviews inputs at the acceptance deadline, then authored boundaries.
    /// Derive the schedule from persisted decision clocks, including after save/load.
    /// Unchanged inputs still skip evaluation in `refresh`.
    pub fn review_due(&self, model: &Model, tick: u64) -> bool {
        tick >= self.held_until && (tick - self.held_until).is_multiple_of(model.0.review_ticks)
    }
    /// Earliest working tick. Petition/refusal still require changed inputs.
    pub fn ready_at(&self) -> u64 {
        self.ready_at
    }
    /// Whether this feasible assignment may progress at the given tick.
    /// The caller must separately check danger/need and all ordinary admission filters.
    pub fn may_work(&self, tick: u64) -> bool {
        matches!(self.evaluation.band, Band::Accept | Band::Delay) && tick >= self.ready_at
    }
    /// Refresh only after relevant input changes, or a real threat/critical-need interruption.
    /// Accepted decisions hold for the authored duration despite ordinary fluctuations.
    /// A delay's first deadline survives changes that remain in the delay band.
    /// Returns true only when an evaluation ran. Model changes require a fresh cache.
    pub fn refresh(
        &mut self,
        model: &Model,
        inputs: Inputs,
        tick: u64,
        interrupted: bool,
    ) -> Result<bool, &'static str> {
        Inputs::new(inputs.0)?;
        if !interrupted
            && ((self.evaluation.band == Band::Accept && tick < self.held_until)
                || self.inputs == inputs)
        {
            return Ok(false);
        }
        let mut next = Self::new(model, inputs, tick)?;
        if !interrupted
            && self.evaluation.band == Band::Delay
            && next.evaluation.band == Band::Delay
        {
            next.ready_at = self.ready_at;
        }
        *self = next;
        Ok(true)
    }
}
