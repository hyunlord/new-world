//! Steward UI reads and mode command forwarding through the ordinary command log.

use godot::prelude::*;
use sim_core::colony::steward::{rules, StewardScope};
use sim_core::colony::{Command, CommandResult, RejectReason};
use sim_engine::{SimEngine, SimResources};

/// Persisted steward mode and successful action provenance, never inferred completion.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StewardView {
    /// Whether automatic planning is enabled.
    pub enabled: bool,
    /// Extended mode: production bills and teach.
    pub extended: bool,
    /// Independent automatic defence toggle.
    pub defence_enabled: bool,
    /// Actual count from the most recent recruitment batch.
    pub defence_count: u16,
    /// Defenders still owned by automation.
    pub defence_active_count: usize,
    /// All=0, housing=1, food=2.
    pub scope: u8,
    /// Successful automatic action sequence.
    pub sequence: u64,
    /// Most recent successful rule, absent before an action.
    pub last_rule: Option<u16>,
    /// Tick of that action.
    pub last_tick: u64,
    /// Localization key from the rule data, empty if unavailable.
    pub last_label: String,
    /// Distinct rules with retained accepted-order provenance, in id order.
    pub accepted_rules: Vec<u16>,
    /// Every configured rule id and localization key, in id order, for historical entries.
    pub labels: Vec<(u16, String)>,
}

/// Read persisted provenance without changing mode, cooldowns or command history.
pub fn collect_steward(res: &SimResources) -> StewardView {
    let state = &res.steward;
    let mut labels: Vec<_> = rules().map_or_else(
        |_| Vec::new(),
        |data| data.rules.iter().map(|r| (r.id, r.label.clone())).collect(),
    );
    labels.sort_by_key(|r| r.0);
    let last_label = rules()
        .ok()
        .and_then(|data| data.rules.iter().find(|r| Some(r.id) == state.last_rule))
        .map_or_else(String::new, |r| r.label.clone());
    let mut accepted_rules: Vec<u16> = state
        .owned
        .iter()
        .map(|r| r.rule)
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    if state.defence.last_count > 0 {
        if let Ok(data) = rules() {
            accepted_rules.extend(
                data.rules
                    .iter()
                    .filter(|r| {
                        matches!(r.action, sim_core::colony::steward::Action::Defence { .. })
                    })
                    .map(|r| r.id),
            );
            accepted_rules.sort_unstable();
            accepted_rules.dedup();
        }
    }
    StewardView {
        enabled: state.enabled,
        extended: state.extended,
        defence_enabled: state.defence.enabled,
        defence_count: state.defence.last_count,
        defence_active_count: state.defence.owned_ids.len(),
        scope: state.scope.code(),
        sequence: state.sequence,
        last_rule: state.last_rule,
        last_tick: state.last_tick,
        last_label,
        accepted_rules,
        labels,
    }
}

/// Parse the UI scope once and log a valid mode change through the ordinary command path.
pub fn submit_set_steward(engine: &mut SimEngine, on: bool, scope: i64) -> CommandResult {
    let Some(scope) = u8::try_from(scope).ok().and_then(StewardScope::from_code) else {
        return CommandResult::rejected(RejectReason::Unknown);
    };
    sim_systems::commands::submit(engine, Command::SetSteward { on, scope })
}

pub(super) fn steward_to_dict(v: &StewardView) -> VarDictionary {
    let mut d = VarDictionary::new();
    d.set("enabled", v.enabled);
    d.set("extended", v.extended);
    d.set("defence_enabled", v.defence_enabled);
    d.set("defence_count", i64::from(v.defence_count));
    d.set(
        "defence_active_count",
        i64::try_from(v.defence_active_count).unwrap_or(i64::MAX),
    );
    d.set("scope", i64::from(v.scope));
    d.set("sequence", i64::try_from(v.sequence).unwrap_or(i64::MAX));
    d.set("last_rule", v.last_rule.map_or(-1, i64::from));
    d.set("last_tick", i64::try_from(v.last_tick).unwrap_or(i64::MAX));
    d.set("last_label", v.last_label.as_str());
    let rules: Vec<i32> = v.accepted_rules.iter().map(|r| i32::from(*r)).collect();
    d.set("accepted_rules", PackedInt32Array::from(rules.as_slice()));
    let mut labels = VarDictionary::new();
    for (id, label) in &v.labels {
        labels.set(i64::from(*id), label.as_str());
    }
    d.set("rules", labels);
    d
}

/// Log the independent defence policy change through the ordinary command path.
pub fn submit_set_steward_defence(engine: &mut SimEngine, on: bool) -> CommandResult {
    sim_systems::commands::submit(engine, Command::SetStewardDefence { on })
}

/// PLAY0a: winter reserve policy, days 0..=30 or a negative value for auto.
pub fn submit_set_reserve_policy(engine: &mut SimEngine, days: i64) -> CommandResult {
    let days = if days < 0 {
        None
    } else {
        match u8::try_from(days) {
            Ok(days) => Some(days),
            Err(_) => {
                return CommandResult::rejected(sim_core::colony::RejectReason::Unknown);
            }
        }
    };
    sim_systems::commands::submit(engine, Command::SetReservePolicy { days })
}

/// PLAY0a: migrant policy by bridge code (0 auto, 1 always, 2 never, 3 food ≥ `days`).
pub fn submit_set_migrant_policy(engine: &mut SimEngine, mode: i64, days: i64) -> CommandResult {
    use sim_core::colony::policy::MigrantPolicy;
    let policy = match (mode, u8::try_from(days)) {
        (0, _) => MigrantPolicy::Auto,
        (1, _) => MigrantPolicy::Always,
        (2, _) => MigrantPolicy::Never,
        (3, Ok(days)) => MigrantPolicy::FoodDays(days),
        _ => return CommandResult::rejected(sim_core::colony::RejectReason::Unknown),
    };
    sim_systems::commands::submit(engine, Command::SetMigrantPolicy { policy })
}

/// PLAY0a: one domain's level by bridge code (domain 0..=4, level 1..=5).
pub fn submit_set_domain_priority(
    engine: &mut SimEngine,
    domain: i64,
    level: i64,
) -> CommandResult {
    let (Some(domain), Ok(level)) = (
        u8::try_from(domain)
            .ok()
            .and_then(sim_core::colony::policy::Domain::from_code),
        u8::try_from(level),
    ) else {
        return CommandResult::rejected(sim_core::colony::RejectReason::Unknown);
    };
    sim_systems::commands::submit(engine, Command::SetDomainPriority { domain, level })
}

/// PLAY0a: the player policy as plain values for the policy panel.
pub fn policy_to_dict(engine: &SimEngine) -> VarDictionary {
    let p = &engine.resources.policy;
    let mut d = VarDictionary::new();
    d.set("reserve_days", p.reserve_days.map_or(-1, i64::from));
    d.set(
        "reserve_auto_days",
        i64::from(engine.resources.rules.calendar.days_per_season),
    );
    let (mode, days) = match p.migrants {
        sim_core::colony::policy::MigrantPolicy::Auto => (0, 0),
        sim_core::colony::policy::MigrantPolicy::Always => (1, 0),
        sim_core::colony::policy::MigrantPolicy::Never => (2, 0),
        sim_core::colony::policy::MigrantPolicy::FoodDays(days) => (3, i64::from(days)),
    };
    d.set("migrant_mode", mode);
    d.set("migrant_days", days);
    let levels: Vec<i32> = p.domains.iter().map(|l| i32::from(*l)).collect();
    d.set("domains", PackedInt32Array::from(levels.as_slice()));
    d.set(
        "reserve_set_tick",
        p.reserve_set
            .map_or(-1, |t| i64::try_from(t).unwrap_or(i64::MAX)),
    );
    d.set(
        "migrants_set_tick",
        p.migrants_set
            .map_or(-1, |t| i64::try_from(t).unwrap_or(i64::MAX)),
    );
    d
}

/// Log the extended steward mode change through the ordinary command path.
pub fn submit_set_steward_extended(engine: &mut SimEngine, on: bool) -> CommandResult {
    sim_systems::commands::submit(engine, Command::SetStewardExtended { on })
}
