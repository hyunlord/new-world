//! Translate existing resident components into bounded will inputs at assignment events.
use super::{Inputs, Model, Term};
use crate::colony::{people::Mood, skills::MAX_LEVEL, wildlife::AnimalState, SkillKind, Skills};
use crate::components::{Sleep, Temperament};

impl Model {
    /// Map the existing components without creating a second personality/needs model.
    /// Missing components retain authored defaults; missing skills mean no trained fit.
    /// Sleep's legacy float is quantized once, rounding down to permille. Non-finite
    /// fatigue is rejected rather than accidentally granting an exhausted person consent.
    /// Trust/duty keep their defaults until a chieftain relation/HEXACO source exists.
    pub fn resident_inputs(
        &self,
        temperament: Option<&Temperament>,
        sleep: Option<&Sleep>,
        mood: Option<&Mood>,
        skills: Option<&Skills>,
        skill: SkillKind,
    ) -> Result<Inputs, &'static str> {
        let mut inputs = self.defaults();
        if let Some(temperament) = temperament {
            inputs = inputs.with(Term::Fear, temperament.ha.min(1000))?;
        }
        if let Some(sleep) = sleep {
            if !sleep.fatigue.is_finite() {
                return Err("non-finite resident fatigue");
            }
            let fatigue =
                (sleep.fatigue.clamp(0.0, Sleep::SATURATION) / Sleep::SATURATION * 1000.0) as u16;
            inputs = inputs.with(Term::Fatigue, fatigue)?;
        }
        if let Some(mood) = mood {
            let neutral = i32::from(self.0.mood_neutral);
            let deficit = (neutral - i32::from(mood.value)).clamp(0, neutral);
            inputs = inputs.with(Term::Discontent, (deficit * 1000 / neutral) as u16)?;
        }
        if let Some(skills) = skills {
            let fit = u16::from(skills.level(skill).min(MAX_LEVEL)) * 1000 / u16::from(MAX_LEVEL);
            inputs = inputs.with(Term::Fit, fit)?;
        }
        Ok(inputs)
    }

    /// Authored risk for a nearby living predator. Distance/species eligibility is
    /// resolved by the runtime against existing wildlife data, never a species name.
    pub fn predator_risk(&self, state: AnimalState) -> u16 {
        self.0.animal_state_risk[usize::from(state.code())]
    }

    /// Entitlement is supplied by the recorded order; this does not create food.
    pub fn ration_reward(&self) -> u16 {
        self.0.ration_reward
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn components_map_to_exact_bounded_inputs_without_mutation() {
        let model = Model::authored().unwrap();
        let temperament = Temperament::from_axes([900, 800, 100, 900]);
        let sleep = Sleep::new(20.0, 0.1);
        let mood = Mood {
            value: 250,
            ..Mood::default()
        };
        let skill = SkillKind::ALL[0];
        let mut skills = Skills::default();
        skills.entries[usize::from(skill.code())].level = 10;
        let inputs = model
            .resident_inputs(
                Some(&temperament),
                Some(&sleep),
                Some(&mood),
                Some(&skills),
                skill,
            )
            .unwrap();
        assert_eq!(inputs.get(Term::Fear), 800);
        assert_eq!(inputs.get(Term::Fatigue), 200);
        assert_eq!(inputs.get(Term::Discontent), 500);
        assert_eq!(inputs.get(Term::Fit), 500);
        assert_eq!(inputs.get(Term::Duty), model.defaults().get(Term::Duty));
        assert_eq!(sleep.fatigue, 20.0);
    }

    #[test]
    fn neutral_and_positive_mood_do_not_create_discontent() {
        let model = Model::authored().unwrap();
        for (value, expected) in [(-20, 1000), (0, 1000), (250, 500), (500, 0), (1000, 0)] {
            let mood = Mood {
                value,
                ..Mood::default()
            };
            let inputs = model
                .resident_inputs(None, None, Some(&mood), None, SkillKind::ALL[0])
                .unwrap();
            assert_eq!(inputs.get(Term::Discontent), expected);
        }
        assert_eq!(
            model
                .resident_inputs(None, None, None, None, SkillKind::ALL[0])
                .unwrap(),
            model.defaults()
        );
    }

    #[test]
    fn malformed_fatigue_is_rejected_and_finite_extremes_are_clamped() {
        let model = Model::authored().unwrap();
        for fatigue in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let sleep = Sleep {
                fatigue,
                growth_rate: 0.0,
            };
            assert!(model
                .resident_inputs(None, Some(&sleep), None, None, SkillKind::ALL[0])
                .is_err());
        }
        for (fatigue, expected) in [(-1.0, 0), (1000.0, 1000)] {
            let sleep = Sleep {
                fatigue,
                growth_rate: 0.0,
            };
            assert_eq!(
                model
                    .resident_inputs(None, Some(&sleep), None, None, SkillKind::ALL[0])
                    .unwrap()
                    .get(Term::Fatigue),
                expected
            );
        }
    }

    #[test]
    fn adapter_balance_is_authored_and_validated() {
        let source = include_str!("../../../data/colony/obedience.ron");
        let model =
            Model::from_ron(&source.replace("mood_neutral: 500", "mood_neutral: 1000")).unwrap();
        assert_eq!(
            model
                .resident_inputs(None, None, Some(&Mood::default()), None, SkillKind::ALL[0])
                .unwrap()
                .get(Term::Discontent),
            500
        );
        assert!(Model::from_ron(&source.replace("mood_neutral: 500", "mood_neutral: 0")).is_err());
        assert!(Model::from_ron(&source.replace(
            "(700, 0, 300, 1000, 1000, 0)",
            "(1001, 0, 300, 1000, 1000, 0)"
        ))
        .is_err());
    }
}
