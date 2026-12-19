//! Marshal plain chieftain projections without evaluating simulation policy in Godot.
use super::{ChieftainView, DecisionView, OrderView};
use godot::prelude::*;
use sim_core::colony::chieftain::{OrderKind, ReturnCondition};
use sim_core::colony::obedience::{Band, Remedy, Term};

fn number(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}
fn band_name(band: Band) -> &'static str {
    match band {
        Band::Accept => "accept",
        Band::Delay => "delay",
        Band::Petition => "petition",
        Band::Refuse => "refuse",
    }
}
fn term_name(term: Term) -> &'static str {
    match term {
        Term::Legitimacy => "legitimacy",
        Term::Duty => "duty",
        Term::Trust => "trust",
        Term::Reward => "reward",
        Term::Fit => "fit",
        Term::Risk => "risk",
        Term::Fear => "fear",
        Term::Fatigue => "fatigue",
        Term::Discontent => "discontent",
        Term::ValueConflict => "value_conflict",
    }
}

pub(in crate::ffi) fn chieftain_to_dict(view: &ChieftainView) -> VarDictionary {
    let mut out = VarDictionary::new();
    out.set("enabled", view.enabled);
    out.set("tick", number(view.tick));
    let mut resources: Array<GString> = Array::new();
    for name in &view.resources {
        resources.push(&GString::from(name.as_str()));
    }
    out.set("resources", resources);
    let mut orders: Array<VarDictionary> = Array::new();
    for order in &view.orders {
        orders.push(&order_to_dict(order, view.tick));
    }
    out.set("orders", orders);
    let mut returns: Array<VarDictionary> = Array::new();
    for trip in &view.returns {
        let mut row = VarDictionary::new();
        row.set("agent_id", number(trip.agent_id));
        row.set("home_x", i64::from(trip.home.0));
        row.set("home_y", i64::from(trip.home.1));
        row.set("hold_reason", trip.hold_reason);
        returns.push(&row);
    }
    out.set("returns", returns);
    let mut resident_holds: Array<VarDictionary> = Array::new();
    for hold in &view.resident_holds {
        let mut row = VarDictionary::new();
        row.set("agent_id", number(hold.agent_id));
        row.set("hold_reason", hold.hold_reason);
        resident_holds.push(&row);
    }
    out.set("resident_holds", resident_holds);
    out
}

fn order_to_dict(view: &OrderView, tick: u64) -> VarDictionary {
    let mut row = VarDictionary::new();
    row.set("id", number(view.id));
    row.set("issued", number(view.order.issued));
    row.set("status", view.status);
    row.set("progress_kind", view.progress_kind);
    row.set("progress_done", number(view.progress_done));
    row.set("progress_total", number(view.progress_total));
    match &view.order.kind {
        OrderKind::Build {
            site,
            priority,
            max_workers,
        } => {
            row.set("family", "build");
            row.set("site", i64::from(*site));
            row.set("priority", i64::from(*priority));
            row.set("max_workers", i64::from(*max_workers));
        }
        OrderKind::FoodStock { days, min_workers } => {
            row.set("family", "food_stock");
            row.set("days", i64::from(*days));
            row.set("min_workers", i64::from(*min_workers));
        }
        OrderKind::WorkZone {
            resource,
            min,
            max,
            workers,
            days,
            until,
            return_when,
            ..
        } => {
            row.set("family", "work_zone");
            row.set("resource", resource.name());
            row.set("min_x", i64::from(min.0));
            row.set("min_y", i64::from(min.1));
            row.set("max_x", i64::from(max.0));
            row.set("max_y", i64::from(max.1));
            row.set("workers", i64::from(*workers));
            row.set("days", i64::from(*days));
            row.set("until", number(*until));
            row.set(
                "stock_target",
                match return_when {
                    ReturnCondition::DaysElapsed => 0,
                    ReturnCondition::StockReached(n) => i64::from(*n),
                },
            );
        }
    }
    let mut decisions: Array<VarDictionary> = Array::new();
    for decision in &view.decisions {
        decisions.push(&decision_to_dict(decision, tick));
    }
    row.set("decisions", decisions);
    let mut prefilters: Array<VarDictionary> = Array::new();
    for prefilter in &view.prefilters {
        let mut blocked = VarDictionary::new();
        blocked.set("agent_id", number(prefilter.agent_id));
        blocked.set("reason", prefilter.reason);
        prefilters.push(&blocked);
    }
    row.set("prefilters", prefilters);
    row
}

fn decision_to_dict(view: &DecisionView, tick: u64) -> VarDictionary {
    let mut row = VarDictionary::new();
    let evaluation = view.held.evaluation();
    row.set("agent_id", number(view.agent_id));
    row.set("active", view.active);
    row.set(
        "reassigned_to",
        view.reassigned_to.map(number).unwrap_or(-1),
    );
    row.set("rest_pending", view.rest_pending);
    row.set("hold_reason", view.hold_reason);
    row.set("score_milli", i64::from(evaluation.score));
    row.set("band", band_name(evaluation.band));
    row.set("speed_permille", i64::from(evaluation.speed_permille));
    row.set("ready_at", number(view.held.ready_at()));
    row.set("held_until", number(view.held.held_until()));
    row.set(
        "may_work",
        view.reassigned_to.is_none() && view.hold_reason.is_empty() && view.held.may_work(tick),
    );
    let mut terms: Array<VarDictionary> = Array::new();
    for (term, value) in evaluation.top_terms() {
        let mut term_row = VarDictionary::new();
        term_row.set("term", term_name(term));
        term_row.set("value_milli", i64::from(value));
        terms.push(&term_row);
    }
    row.set("terms", terms);
    let mut remedies: Array<VarDictionary> = Array::new();
    for prediction in &view.remedies {
        let mut remedy = VarDictionary::new();
        remedy.set(
            "kind",
            match prediction.remedy {
                Remedy::Escorts => "escorts",
                Remedy::ExtraRation => "extra_ration",
                Remedy::RestFirst => "rest_first",
                Remedy::PickSomeoneElse(_) => "pick_someone_else",
            },
        );
        if let Remedy::PickSomeoneElse(id) = prediction.remedy {
            remedy.set("replacement_id", number(id));
        }
        remedy.set("delta_milli", i64::from(prediction.delta));
        remedy.set("score_milli", i64::from(prediction.evaluation.score));
        remedy.set("band", band_name(prediction.evaluation.band));
        remedy.set(
            "available",
            match prediction.remedy {
                Remedy::RestFirst => view.rest_available,
                Remedy::ExtraRation => view.ration_available,
                Remedy::Escorts => view.escorts_available,
                Remedy::PickSomeoneElse(_) => true,
            },
        );
        remedies.push(&remedy);
    }
    row.set("remedies", remedies);
    row
}
