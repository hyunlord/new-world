//! Pure counterfactuals; the runtime must fulfill escorts/rations/rest before using changed inputs.
use super::{Band, Evaluation, Inputs, Model, Term};
use crate::components::AgentId;

/// Player actions, not content kinds. Prediction never applies these actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Remedy {
    /// Requires two real escorts; reduce risk only once they are present.
    Escorts,
    /// Requires the order's additional ration entitlement to be granted.
    ExtraRation,
    /// Requires actual sleep to reach the authored fatigue level.
    RestFirst,
    /// Assign the indicated eligible candidate instead.
    PickSomeoneElse(AgentId),
}

/// A single-action prediction, evaluated by the same model as an actual decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemedyPrediction {
    /// Action that must be fulfilled first.
    pub remedy: Remedy,
    /// Exact counterfactual inputs; not a mutation of live components.
    pub inputs: Inputs,
    /// Result if these inputs become real (other inputs held constant).
    pub evaluation: Evaluation,
    /// Improvement over the current decision, in milli-points.
    pub delta: i32,
}
impl Model {
    /// Compute at most two beneficial remedies, ordered by score improvement, then action/id.
    /// `alternates` must already exclude the current person and ineligible candidates.
    /// A candidate's inputs must describe the same task, including its danger.
    /// `escorts_available` requires two eligible, unused defenders and no escort remedy
    /// already assigned to this order. Existing escorts must never be counted twice.
    pub fn remedies(
        &self,
        inputs: Inputs,
        alternates: &[(AgentId, Inputs)],
        escorts_available: bool,
    ) -> Result<Vec<RemedyPrediction>, &'static str> {
        let current = self.evaluate(inputs)?;
        if current.band == Band::Accept {
            return Ok(Vec::new());
        }
        let mut choices = vec![
            (
                Remedy::Escorts,
                inputs.with(
                    Term::Risk,
                    inputs
                        .get(Term::Risk)
                        .saturating_sub(self.0.escort_risk_reduction),
                )?,
            ),
            (
                Remedy::ExtraRation,
                inputs.with(
                    Term::Reward,
                    inputs.get(Term::Reward).max(self.0.ration_reward),
                )?,
            ),
            (
                Remedy::RestFirst,
                inputs.with(
                    Term::Fatigue,
                    inputs.get(Term::Fatigue).min(self.0.rested_fatigue),
                )?,
            ),
        ];
        let mut best: Option<(AgentId, Inputs, i32)> = None;
        for &(id, other) in alternates {
            let score = self.evaluate(other)?.score;
            if best.as_ref().is_none_or(|(best_id, _, best_score)| {
                score > *best_score || (score == *best_score && id < *best_id)
            }) {
                best = Some((id, other, score));
            }
        }
        if let Some((id, other, _)) = best {
            choices.push((Remedy::PickSomeoneElse(id), other));
        }
        let mut predictions = Vec::new();
        for (remedy, changed) in choices {
            if remedy == Remedy::Escorts && !escorts_available {
                continue;
            }
            let evaluation = self.evaluate(changed)?;
            let delta = evaluation.score - current.score;
            if delta > 0 {
                predictions.push(RemedyPrediction {
                    remedy,
                    inputs: changed,
                    evaluation,
                    delta,
                });
            }
        }
        predictions.sort_by_key(|p| (std::cmp::Reverse(p.delta), p.remedy));
        predictions.truncate(2);
        Ok(predictions)
    }
}
