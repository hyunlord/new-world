//! Physical nonfood batches: consumed inputs await qualifying work and output space.
use serde::{Deserialize, Serialize};

use super::{BillId, ItemSpec, WorkshopId};

/// A batch owns its workshop slot until output is placed or the workshop is lost.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassiveBatch {
    /// Physical workshop that owns this batch.
    pub workshop: WorkshopId,
    /// Bill that started the transform.
    pub bill: BillId,
    /// Output placement origin.
    pub tile: (u32, u32),
    /// Exact uncreated output; no physical items exist until placement commits.
    pub output: ItemSpec,
    /// Output count.
    pub count: u16,
    /// Qualifying simulation ticks still required; zero retains output ownership.
    pub remaining_ticks: u64,
    /// Whether a cardinal river neighbour is required for time to advance.
    pub requires_river: bool,
}

/// CONTENT1 (D-CONTENT1-7): a started craft whose crafter was pulled away. Its inputs were
/// consumed at the start and stay in the workshop as work in progress (the charge stays in the
/// furnace); the next qualified crafter of the bill resumes it without consuming new inputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CraftWip {
    /// Workshop holding the consumed inputs.
    pub workshop: WorkshopId,
    /// Bill the craft was started for.
    pub bill: BillId,
    /// The first input's material (the output's material).
    pub material: Option<crate::material::MaterialId>,
    /// Cultivated-origin share of the consumed food inputs.
    pub origin: super::cultivation::OriginShare,
    /// Work ticks still to do.
    pub ticks_left: u32,
    /// CONTENT1 (D-CONTENT1-10): the crafter who started it; they resume it first.
    pub owner: crate::components::AgentId,
    /// Tick it was parked.
    pub parked_at: u64,
    /// Why its crafter was pulled away.
    pub reason: crate::colony::CancelReason,
    /// The player handed it to `owner` (`order_handover`).
    pub ordered: bool,
}

/// Ordered batches, persisted separately from historical resource bodies.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessingState {
    /// Stable craft-completion order, independent of map iteration.
    pub pending: Vec<PassiveBatch>,
    /// Parked crafts in park order; persisted in the format27 tail.
    #[serde(skip)]
    pub wip: Vec<CraftWip>,
}
