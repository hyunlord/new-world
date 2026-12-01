//! Godot marshalling for immutable food observations.
use super::{FoodStackView, FoodSummaryView, PersonFoodView, PlantView};
use godot::prelude::*;
fn integer(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}
fn ints(values: impl Iterator<Item = i64>) -> PackedInt64Array {
    PackedInt64Array::from(values.collect::<Vec<_>>().as_slice())
}
pub(in crate::ffi) fn plants_to_dict(rows: &[PlantView]) -> VarDictionary {
    let mut out = VarDictionary::new();
    out.set("xs", ints(rows.iter().map(|r| i64::from(r.tile.0))));
    out.set("ys", ints(rows.iter().map(|r| i64::from(r.tile.1))));
    out.set("kinds", ints(rows.iter().map(|r| i64::from(r.kind))));
    out.set("phases", ints(rows.iter().map(|r| i64::from(r.phase))));
    out.set("units", ints(rows.iter().map(|r| i64::from(r.units))));
    out
}
pub(in crate::ffi) fn person_food_to_dict(row: Option<&PersonFoodView>) -> VarDictionary {
    let mut out = VarDictionary::new();
    out.set("found", row.is_some());
    let Some(row) = row else {
        return out;
    };
    out.set("agent_id", integer(row.agent));
    out.set("hunger", f64::from(row.hunger));
    out.set(
        "meal_kinds",
        ints(row.meals.iter().map(|meal| i64::from(meal.item.code()))),
    );
    out.set(
        "meal_ticks",
        ints(row.meals.iter().map(|meal| integer(meal.tick))),
    );
    let groups: Vec<GString> = row.groups.iter().map(GString::from).collect();
    out.set("groups", PackedStringArray::from(groups.as_slice()));
    out
}
pub(in crate::ffi) fn stacks_to_dict(rows: &[FoodStackView]) -> VarDictionary {
    let mut out = VarDictionary::new();
    out.set("kinds", ints(rows.iter().map(|r| i64::from(r.kind))));
    out.set("counts", ints(rows.iter().map(|r| i64::from(r.count))));
    out.set(
        "remaining_days",
        ints(rows.iter().map(|r| r.remaining.map_or(-1, i64::from))),
    );
    let storage: Vec<GString> = rows.iter().map(|r| GString::from(r.storage)).collect();
    out.set("storage", PackedStringArray::from(storage.as_slice()));
    out
}
pub(in crate::ffi) fn summary_to_dict(row: Option<&FoodSummaryView>) -> VarDictionary {
    let mut out = VarDictionary::new();
    out.set("found", row.is_some());
    let Some(row) = row else {
        return out;
    };
    out.set("stored_units", integer(row.stored));
    out.set("daily_milli", integer(row.daily_milli));
    out.set("winter_need", integer(row.winter_need));
    out.set("winter_in", i64::from(row.winter_in));
    out.set("preparing", row.preparing);
    out.set("expiring_units", integer(row.expiring));
    // PLAY0a forecast panel and the food_forecast alert.
    let f = &row.forecast;
    out.set("food_days", i64::from(f.food_days));
    out.set("spoil_units", integer(f.spoil_units));
    out.set("reserve_days", i64::from(f.reserve_days));
    out.set("reserve_set", f.reserve_set);
    out.set("reserve_need_units", integer(f.need_units));
    out.set("reserve_missing_units", integer(f.missing_units));
    out.set("short_in", f.short_in.map_or(-1, i64::from));
    // Review fix Q2: the alert fires on the gap left after the steward's expected harvest.
    out.set("warn_in", f.warn_in.map_or(-1, i64::from));
    out.set("expected_units", integer(f.expected_units));
    out.set("short", f.warn_in.is_some());
    out.set("sick", i64::from(f.sick));
    out.set("firewood_days", row.firewood_days);
    out.set("reserve_order_day", row.reserve_order_day);
    out.set("migrant_order_day", row.migrant_order_day);
    out.set("migrant_policy", row.migrant_policy.0);
    out.set("migrant_policy_days", row.migrant_policy.1);
    out.set("x", i64::from(row.tile.0));
    out.set("y", i64::from(row.tile.1));
    out
}
