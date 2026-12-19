//! Player order ownership and assignment decisions, persisted separately from legacy colony layouts.
use super::{obedience::HeldDecision, ItemKind};
use crate::components::AgentId;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Player-owned category; an accepted order permanently claims its category while mode is enabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum OrderFamily {
    /// Physical construction.
    Build,
    /// Continuous food reserves.
    FoodStock,
    /// Bounded gathering expeditions.
    WorkZone,
}

/// Ending condition for a gathering expedition; its duration is always a hard upper bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReturnCondition {
    /// Return at the ordered deadline.
    DaysElapsed,
    /// Return once colony stock of the ordered resource reaches this count.
    StockReached(u32),
}

/// Validated player parameters and identities of the existing physical work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrderKind {
    /// Existing building site, with admission constraints for its jobs.
    Build {
        /// Persistent template-site identity.
        site: u32,
        /// Priority, one highest through three lowest.
        priority: u8,
        /// Maximum simultaneous workers, one through eight.
        max_workers: u8,
    },
    /// Continuous reserve target, independent of the winter-only reserve policy.
    FoodStock {
        /// Target food days, two through twelve.
        days: u8,
        /// Minimum workers while below the target, zero through ten.
        min_workers: u8,
    },
    /// Named-resource expedition using ordinary designations.
    WorkZone {
        /// Data-defined gathered item.
        resource: ItemKind,
        /// Ordered rectangle lower corner.
        min: (u32, u32),
        /// Ordered rectangle upper corner.
        max: (u32, u32),
        /// Exact matching targets successfully designated at admission.
        tiles: Vec<(u32, u32)>,
        /// Maximum dispatched people, one through six.
        workers: u8,
        /// Duration in calendar days, one through four.
        days: u8,
        /// Absolute return deadline.
        until: u64,
        /// Earlier return condition.
        return_when: ReturnCondition,
    },
}
impl OrderKind {
    /// Owning category.
    pub fn family(&self) -> OrderFamily {
        match self {
            Self::Build { .. } => OrderFamily::Build,
            Self::FoodStock { .. } => OrderFamily::FoodStock,
            Self::WorkZone { .. } => OrderFamily::WorkZone,
        }
    }
    /// Validate bounded player parameters before accepting or decoding them.
    pub fn valid(&self) -> bool {
        match self {
            Self::Build {
                priority,
                max_workers,
                ..
            } => (1..=3).contains(priority) && (1..=8).contains(max_workers),
            Self::FoodStock { days, min_workers } => (2..=12).contains(days) && *min_workers <= 10,
            Self::WorkZone {
                min,
                max,
                workers,
                days,
                return_when,
                tiles,
                ..
            } => {
                (1..=6).contains(workers)
                    && (1..=4).contains(days)
                    && min.0 <= max.0
                    && min.1 <= max.1
                    && !tiles.is_empty()
                    && tiles
                        .iter()
                        .all(|t| t.0 >= min.0 && t.0 <= max.0 && t.1 >= min.1 && t.1 <= max.1)
                    && !matches!(return_when, ReturnCondition::StockReached(0))
            }
        }
    }
}

/// Persistent order metadata; the existing jobs and resource ledgers own physical progress.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Order {
    /// Admission tick from the command log.
    pub issued: u64,
    /// Validated order and physical target identities.
    pub kind: OrderKind,
}

/// Format32 state. Default is the legacy autonomous mode; new colonies explicitly opt in.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChieftainState {
    /// Whether player ownership suppresses automatic projects.
    pub enabled: bool,
    /// Categories successfully ordered at least once.
    pub ordered: BTreeSet<OrderFamily>,
    /// Monotonic order identity, starting at zero.
    pub next_order: u64,
    /// Orders in identity order.
    pub orders: BTreeMap<u64, Order>,
    /// Per-order, per-person held acceptance/delay decisions.
    pub decisions: BTreeMap<(u64, AgentId), HeldDecision>,
}
impl ChieftainState {
    /// Whether the steward must leave this category to the player.
    pub fn suppresses(&self, family: OrderFamily) -> bool {
        self.enabled && self.ordered.contains(&family)
    }
    /// Validate order identities and parameters on save/load.
    pub fn validate(&self) -> Result<(), String> {
        if self.orders.iter().any(|(id, order)| {
            *id >= self.next_order
                || !order.kind.valid()
                || !self.ordered.contains(&order.kind.family())
        }) || self
            .decisions
            .keys()
            .any(|(order, _)| !self.orders.contains_key(order))
        {
            return Err("invalid chieftain order state".into());
        }
        Ok(())
    }
    /// Record an already-admitted physical order. Callers check capacity before mutating work.
    pub fn record(&mut self, kind: OrderKind, tick: u64) -> Option<u64> {
        if !kind.valid() {
            return None;
        }
        let next = self.next_order.checked_add(1)?;
        let id = self.next_order;
        self.ordered.insert(kind.family());
        self.orders.insert(id, Order { issued: tick, kind });
        self.next_order = next;
        Some(id)
    }
}

/// Recorded permission to defer work until real sleep has recovered the person's fatigue.
/// An optional ECS component keeps earlier format32 order tails byte-compatible.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderRest {
    /// Order whose delayed/petitioned/refused assignment prompted the remedy.
    pub order: u64,
    /// True only after the ordinary sleep lifecycle was observed consuming sleep.
    pub slept: bool,
}

/// A retired expedition worker's physical return destination.
/// Optional format32 state; absent in worlds that have never begun a return.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderReturn {
    /// Reachable settlement hearth selected when the owned expedition job ends.
    pub home: (u32, u32),
}

/// Bonus meals physically delivered for particular orders. Optional format32 state.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderRation {
    /// Orders for which this person already received the one-time additional meal.
    pub orders: BTreeSet<u64>,
}

/// Actual expedition assignments retained after their individual gathering jobs end.
/// Optional format32 state; held will decisions alone never prove participation.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderExpedition {
    /// Active expeditions whose retirement still owes this person a return trip.
    pub orders: BTreeSet<u64>,
}

/// A real defender assigned to guard a beneficiary's work-zone task. Optional format32 state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderEscort {
    /// Existing player expedition identity.
    pub order: u64,
    /// Person whose assignment needs protection.
    pub beneficiary: crate::components::AgentId,
    /// Reachable resource post; updates to the beneficiary's actual job destination.
    pub post: (u32, u32),
}

/// Source-person exemptions and concrete replacement intents. Optional format32 state.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderReassignment {
    /// The source stays excused for the lifetime of each order.
    pub orders: BTreeMap<u64, ReplacementIntent>,
}

/// A named replacement for one actual gathering task; no reservation exists until admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplacementIntent {
    /// Stable identity of the chosen resident.
    pub agent: AgentId,
    /// Concrete target revalidated by ordinary job admission.
    pub kind: super::JobKind,
    /// Cleared only after assignment, target removal, or loss of the alternate.
    pub pending: bool,
}
