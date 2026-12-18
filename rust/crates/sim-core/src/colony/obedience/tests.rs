//! Formula, authored-data and decision lifecycle regression tests.
use super::*;

const SOURCE: &str = include_str!("../../../data/colony/obedience.ron");
fn model() -> Model {
    Model::authored().expect("authored obedience model")
}
fn changed(input: Inputs, term: Term, value: u16) -> Inputs {
    input.with(term, value).expect("bounded")
}

#[test]
fn exact_formula_and_signed_explanation() {
    let model = model();
    let inputs = Inputs::new([500, 500, 500, 500, 500, 500, 500, 200, 100, 0]).unwrap();
    let result = model.evaluate(inputs).unwrap();
    assert_eq!(result.score, 60000);
    assert_eq!(result.band, Band::Delay);
    assert_eq!(
        result.contributions,
        [10000, 7500, 5000, 5000, 5000, -15000, 0, -5000, -2500, 0]
    );
    assert_eq!(
        result.top_terms(),
        vec![
            (Term::Risk, -15000),
            (Term::Legitimacy, 10000),
            (Term::Duty, 7500)
        ]
    );
    assert_eq!(result.biggest_negative(), Some((Term::Risk, -15000)));
}

#[test]
fn all_band_edges_are_exact_millipoints() {
    for (score, band) in [
        (24999, Band::Refuse),
        (25000, Band::Petition),
        (44999, Band::Petition),
        (45000, Band::Delay),
        (64999, Band::Delay),
        (65000, Band::Accept),
    ] {
        let source = SOURCE.replace("base: 50000", &format!("base: {score}"));
        let model = Model::from_ron(&source).unwrap();
        assert_eq!(
            model.evaluate(Inputs::new([0; 10]).unwrap()).unwrap().band,
            band
        );
    }
}

#[test]
fn speed_and_delay_endpoints_and_clamps() {
    for (score, speed, delay) in [
        (24999, 0, 0),
        (25000, 0, 0),
        (45000, 700, 300),
        (64999, 700, 60),
        (65000, 1000, 0),
        (100000, 1250, 0),
        (200000, 1250, 0),
    ] {
        let model =
            Model::from_ron(&SOURCE.replace("base: 50000", &format!("base: {score}"))).unwrap();
        let result = model.evaluate(Inputs::new([0; 10]).unwrap()).unwrap();
        assert_eq!((result.speed_permille, result.delay_ticks), (speed, delay));
    }
}

#[test]
fn changed_authored_data_changes_behavior_without_code() {
    let original = model();
    let source = SOURCE
        .replace("base: 50000", "base: 40000")
        .replace("delayed_speed: 700", "delayed_speed: 600");
    let altered = Model::from_ron(&source).unwrap();
    assert_eq!(
        original.evaluate(original.defaults()).unwrap().band,
        Band::Accept
    );
    let result = altered.evaluate(altered.defaults()).unwrap();
    assert_eq!(result.band, Band::Delay);
    assert_eq!(result.speed_permille, 600);
}

#[test]
fn invalid_inputs_and_deserialized_values_are_rejected() {
    assert!(Inputs::new([1001; 10]).is_err());
    let invalid = Inputs([u16::MAX; 10]);
    assert!(model().evaluate(invalid).is_err());
    let mut held = HeldDecision::new(&model(), model().defaults(), 0).unwrap();
    assert!(held.refresh(&model(), invalid, 1, false).is_err());
}

#[test]
fn malformed_and_unsafe_models_fail_closed() {
    for (before, after) in [
        ("base: 50000", "base: -2147483648"),
        ("25000, 45000, 65000", "45000, 45000, 65000"),
        ("full_speed_score: 100000", "full_speed_score: 65000"),
        ("hold_ticks: 100", "hold_ticks: 0"),
        ("risk_offset: 500", "risk_offset: 1001"),
        ("60, 300", "300, 60"),
        ("1000, 1250", "0, 1250"),
        ("rested_fatigue: 200", "rested_fatigue: 1001"),
        ("-30, 0, -25", "-30, 1, -25"),
        ("base: 50000", "unknown: 1, base: 50000"),
    ] {
        assert!(SOURCE.contains(before));
        assert!(
            Model::from_ron(&SOURCE.replace(before, after)).is_err(),
            "accepted {after}"
        );
    }
    assert!(Model::from_ron("(").is_err());
}

#[test]
fn extreme_valid_inputs_and_delays_do_not_overflow() {
    let source = SOURCE.replace("60, 300", "60, 18446744073709551615");
    let model = Model::from_ron(&source).unwrap();
    let all = model.evaluate(Inputs::new([1000; 10]).unwrap()).unwrap();
    assert_eq!(all.score, 0);
    let delayed = changed(model.defaults(), Term::Fatigue, 500);
    let held = HeldDecision::new(&model, delayed, u64::MAX - 1).unwrap();
    assert_eq!(held.ready_at(), u64::MAX);
}

#[test]
fn acceptance_holds_then_changed_inputs_recompute_at_expiry() {
    let model = model();
    let initial = model.defaults();
    let tired = changed(initial, Term::Fatigue, 1000);
    let mut held = HeldDecision::new(&model, initial, 10).unwrap();
    assert!(!held.refresh(&model, tired, 109, false).unwrap());
    assert_eq!(held.evaluation().band, Band::Accept);
    assert!(held.refresh(&model, tired, 110, false).unwrap());
    assert_eq!(held.evaluation().band, Band::Delay);
    assert!(!held.may_work(110));
    assert!(held.may_work(held.ready_at()));
}

#[test]
fn critical_interruption_bypasses_hold_and_repeated_unchanged_inputs_do_not_evaluate() {
    let model = model();
    let initial = model.defaults();
    let mut held = HeldDecision::new(&model, initial, 10).unwrap();
    assert!(!held.refresh(&model, initial, 1000, false).unwrap());
    assert!(held
        .refresh(&model, changed(initial, Term::Fatigue, 1000), 11, true)
        .unwrap());
    assert_eq!(held.evaluation().band, Band::Delay);
}

#[test]
fn delay_deadline_survives_changed_inputs_in_same_band() {
    let model = model();
    let input = changed(model.defaults(), Term::Fatigue, 500);
    let mut held = HeldDecision::new(&model, input, 10).unwrap();
    let deadline = held.ready_at();
    for tick in 11..deadline + 10 {
        let input = changed(input, Term::Fatigue, 500 + (tick % 2) as u16);
        held.refresh(&model, input, tick, false).unwrap();
        assert_eq!(held.ready_at(), deadline);
    }
    assert!(held.may_work(deadline));
}

#[test]
fn held_decision_round_trip_preserves_delay() {
    let model = model();
    let held =
        HeldDecision::new(&model, changed(model.defaults(), Term::Fatigue, 500), 20).unwrap();
    let encoded = ron::to_string(&held).unwrap();
    let restored: HeldDecision = ron::from_str(&encoded).unwrap();
    assert_eq!(restored, held);
    assert!(!restored.may_work(restored.ready_at() - 1));
    assert!(restored.may_work(restored.ready_at()));
}

#[test]
fn refusal_and_petition_never_progress_after_time_alone() {
    let model = model();
    for fatigue in [0, 1000] {
        let input = changed(
            changed(model.defaults(), Term::Risk, 1000),
            Term::Fatigue,
            fatigue,
        );
        let held = HeldDecision::new(&model, input, 0).unwrap();
        assert!(matches!(
            held.evaluation().band,
            Band::Petition | Band::Refuse
        ));
        assert!(!held.may_work(u64::MAX));
    }
}

#[test]
fn remedy_predictions_match_reevaluation_and_never_mutate_inputs() {
    let model = model();
    let input = changed(
        changed(model.defaults(), Term::Risk, 800),
        Term::Fatigue,
        600,
    );
    let original = input;
    let choices = model.remedies(input, &[], true).unwrap();
    assert_eq!(choices.len(), 2);
    assert_eq!(choices[0].remedy, Remedy::Escorts);
    assert_eq!(choices[0].delta, 15000);
    assert_eq!(choices[1].remedy, Remedy::RestFirst);
    assert_eq!(choices[1].delta, 10000);
    for choice in choices {
        assert_eq!(model.evaluate(choice.inputs).unwrap(), choice.evaluation);
    }
    assert_eq!(input, original);
}

#[test]
fn remedies_omit_noops_and_select_best_alternate_independent_of_iteration_order() {
    let model = model();
    let unhappy = changed(
        changed(model.defaults(), Term::Discontent, 1000),
        Term::Reward,
        1000,
    );
    assert!(model.remedies(unhappy, &[], true).unwrap().is_empty());
    let choices = model
        .remedies(
            unhappy,
            &[(8, model.defaults()), (2, model.defaults())],
            true,
        )
        .unwrap();
    assert_eq!(choices.len(), 1);
    assert_eq!(choices[0].remedy, Remedy::PickSomeoneElse(2));
    assert!(model
        .remedies(model.defaults(), &[], true)
        .unwrap()
        .is_empty());
}

#[test]
fn temperament_ha_changes_bands_for_same_danger_without_separate_traits() {
    let model = model();
    let input = changed(model.defaults(), Term::Risk, 800);
    let low = model.evaluate(changed(input, Term::Fear, 0)).unwrap();
    let high = model.evaluate(changed(input, Term::Fear, 1000)).unwrap();
    assert_eq!(low.band, Band::Delay);
    assert_eq!(high.band, Band::Petition);
    assert_eq!(low.score - high.score, 24000);
}

#[test]
fn fulfilled_rations_and_unavailable_escorts_are_not_offered_again() {
    let model = model();
    let input = changed(
        changed(model.defaults(), Term::Risk, 800),
        Term::Reward,
        500,
    );
    assert_eq!(model.evaluate(input).unwrap().band, Band::Delay);
    assert!(model.remedies(input, &[], false).unwrap().is_empty());
    let offered = model.remedies(input, &[], true).unwrap();
    assert_eq!(offered.len(), 1);
    assert_eq!(offered[0].remedy, Remedy::Escorts);
}

#[test]
fn hold_expiry_is_schedulable_without_polling_or_another_input_change() {
    let model = model();
    let mut held = HeldDecision::new(&model, model.defaults(), 20).unwrap();
    let changed_once = changed(model.defaults(), Term::Fatigue, 900);
    assert!(!held.refresh(&model, changed_once, 21, false).unwrap());
    let due = held.held_until();
    assert_eq!(due, 120);
    assert!(held.refresh(&model, changed_once, due, false).unwrap());
    assert_eq!(held.evaluation(), &model.evaluate(changed_once).unwrap());
}

#[test]
fn active_review_schedule_uses_authored_cadence_and_saved_hold_deadline() {
    let model = model();
    let mut held = HeldDecision::new(&model, model.defaults(), 3).unwrap();
    assert_eq!(held.held_until(), 103);
    for tick in 3..103 {
        assert!(!held.review_due(&model, tick));
    }
    assert!(held.review_due(&model, 103));
    assert!(!held.refresh(&model, model.defaults(), 103, false).unwrap());
    assert!(!held.review_due(&model, 104));
    assert!(held.review_due(&model, 113));
    let custom = Model::from_ron(&SOURCE.replace("review_ticks: 10", "review_ticks: 7")).unwrap();
    assert!(held.review_due(&custom, 110));
    assert!(!held.review_due(&custom, 113));
    assert!(Model::from_ron(&SOURCE.replace("review_ticks: 10", "review_ticks: 0")).is_err());
    let bytes = ron::to_string(&held).unwrap();
    let decoded: HeldDecision = ron::from_str(&bytes).unwrap();
    assert_eq!(decoded, held);
    assert!(decoded.review_due(&model, 113));
}

#[test]
fn explanation_inputs_are_the_held_inputs_not_an_unaccepted_refresh() {
    let model = model();
    let inputs = model.defaults();
    let mut held = HeldDecision::new(&model, inputs, 10).unwrap();
    assert_eq!(held.evaluation().band, Band::Accept);
    let changed = changed(inputs, Term::Fatigue, 1000);
    assert!(!held.refresh(&model, changed, 11, false).unwrap());
    assert_eq!(held.inputs(), inputs);
    assert_eq!(model.evaluate(held.inputs()).unwrap(), *held.evaluation());
    assert!(held
        .refresh(&model, changed, held.held_until(), false)
        .unwrap());
    assert_eq!(held.inputs(), changed);
}
