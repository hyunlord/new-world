//! Save files (M1.5 §7, contract clause C1): the whole simulation state as
//! bytes, and an engine rebuilt from them that ticks exactly as the saved
//! one would have.
//!
//! Format: the 8-byte magic `WORLDSIM`, [`FORMAT_VERSION`] as a little-endian
//! `u32`, then a `bincode` 1.x envelope (varint integers, little endian)
//! containing the catalog revision and opaque body bytes. Revision validation
//! precedes typed body decoding. The body contains current tick, resources,
//! world, systems, Steward state and sparse content identity:
//! - `resources`: every [`SimResources`] field (rules, seed, command log,
//!   colony, chronicle, grids, …) by serde; hash maps and sets are written in
//!   sorted key order (`sim_core::save_serde`). The material blocking cache
//!   is derived and rebuilt on load.
//! - `world`: every entity of every archetype, archetypes in creation order
//!   (empty ones included) and entities in their dense order, each component
//!   column named through the component registry in [`world`], plus the hecs
//!   entity allocator (id range and free list with generations).
//! - `systems`: each registered system's `(name, state)` in execution order
//!   ([`sim_engine::RuntimeSystem::save_state`]).
//!
//! Why this lives in sim-systems and why [`save`] takes `&mut`: the
//! component registry must name `MovementRng` and `InfluenceSample`, which
//! are sim-systems types, and a ready engine needs
//! [`crate::register_default_runtime_systems`]. hecs 0.10 exposes its
//! allocator's free list only through `World::reserve_entity`, which leaves
//! reserved ids in the world; so [`save`] reads the free list that way and
//! then replaces the engine's world by one rebuilt from the bytes it just
//! wrote (the same code path as [`load`]). The engine after a save is
//! therefore the loaded engine; the round-trip tests prove it ticks the same.

mod building_validation;
mod content_validation;
#[cfg(test)]
mod evidence_tests;
mod food_catalog;
#[cfg(test)]
mod food_tests;
mod growth;
mod knowledge_upper;
mod legacy_bronze_v23;
mod legacy_buildings_v18;
mod legacy_food_v13;
mod legacy_food_v16;
mod legacy_growth_v23;
mod legacy_knowledge_v19;
mod legacy_livestock_v20;
mod legacy_metal_v22;
mod legacy_ore_v21;
mod legacy_spine_v17;
mod legacy_steward;
mod legacy_steward_v14;
mod legacy_v9;
mod legacy_weaving_v16;
#[cfg(test)]
mod mind_tests;
mod mind_validation;
mod retention;
mod weaving_validation;
pub mod world;

#[cfg(test)]
mod legacy_codec_tests;

#[cfg(test)]
mod legacy_id_codec_tests;

#[cfg(test)]
mod legacy_pressure_codec_tests;

use std::fmt;

use bincode::Options;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use sim_core::influence::MaterialBlockingCache;
use sim_core::MaterialRegistry;
use sim_engine::{SimEngine, SimResources};

/// The first eight bytes of every save file.
pub const MAGIC: [u8; 8] = *b"WORLDSIM";

/// Save format version; historical versions 6 through 21 are migrated. Bump it
/// whenever a saved type or the layout changes. 2 = M2 (item specs, nodes,
/// workshops and bills, multi-line material needs, tools, skills, priorities);
/// 3 = M3 (door and dug tile columns, navigation paths, space sites, rooms);
/// 4 = M4 (`Knowledge`, seven skills, the ford column, apprenticeship orders,
/// the technology aggregate, new item, recipe, blueprint and job kinds);
/// 5 = M5 (the storyteller, `Sick`, `Apparel`, new item and chronicle kinds,
/// the chronicle's cause table, animals, fights, drafting, mood, bonds); 6 = M5.5 (`Fleeing`, neighbours,
/// migrants, caravans, the trade ledger, need samples, new chronicle kinds and the knowledge source `Migrant`);
/// 7 = optional Steward state; 8 = catalog-bound envelope, full-width content
/// codes and Chronicle causes, sparse completed-construction/tool identity;
/// 9 = full-width pressure provenance and persistent novel illness origins;
/// 10 = tree material identity; 11 = independent steward defence and ownership;
/// 12 = authored mind policy, running choices and independent decision history;
/// 13 = independently persisted seasonal plants and physical food ownership.
/// 14 = persisted food-pressure, meal-source and starvation causal evidence.
/// 15 = explicit extended steward mode and grace-window bookkeeping.
/// 16 = cultivation fields and physical crop-origin accounting.
/// 17 = exact physical garment wear and pending nonfood processing.
/// 18 = data-driven eras, full-width knowledge masks and completed-job practice.
/// 19 = persisted template building sites, selected stations and housing zones.
/// 20 = 128-node practitioner and neighbour masks (lower-word varints unchanged).
/// 21 = livestock sidecar, immutable event witnesses and 26 completed-job counters.
/// 22 = 256-node knowledge upper words and explicit ore deposits/witnesses.
/// 23 = 27 completed-job counters (mining) and the metal-chain provenance tail.
/// 24 = separate growth tail: footfall/path stages, zone provenance and dwelling stages.
/// 25 = workshop last-use ticks and settlement reputation tail (M-GROW 3.4 building looks, 3.6 reputation).
/// 26 = HOUSE1 tail: house history, households and house ownership (`HousingState`).
/// 27 = CONTENT1 tail: crafts parked as work in progress (`ProcessingState::wip`) and the camp sleeping
///      spots (`ColonyState::sleep_spots`) and what each person made lately (`ColonyState::made_by`).
/// 28 = individual discovery evidence, processed keys and knowledge generations.
/// 29 = last-use tick and proficiency anchors for exponential retention.
/// 30 = PLAY0a player policy tail (`SimResources::policy`: reserve days, migrants, domain levels).
/// 31 = v5 M1b life clock: colony days of 1,200 ticks and ages in biological years (one season each). Same
///      layout as 30; a colony save older than 31 is refused ([`SaveError::LifeClock`]), a baseline save loads.
/// 32 = chieftain orders, ownership and held assignment decisions.
pub const FORMAT_VERSION: u32 = 32;
const LIFE_CLOCK_FORMAT_VERSION: u32 = 31;
mod cultivation_catalog;
mod cultivation_validation;
mod legacy_cultivation_v15;

/// Upper bound for one decode (guards against corrupt length prefixes).
const DECODE_LIMIT: u64 = 1 << 31;

/// Why a save or a load failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveError {
    /// The bytes do not start with [`MAGIC`] (not a save file or truncated).
    NotASave,
    /// The file has a different [`FORMAT_VERSION`].
    Version {
        /// The version in the file.
        found: u32,
        /// The version this build reads.
        expected: u32,
    },
    /// Encoding failed.
    Encode(String),
    /// Decoding failed (corrupt or truncated body).
    Decode(String),
    /// The ECS world could not be captured or rebuilt.
    World(String),
    /// A system's state could not be saved or loaded, or the registered
    /// systems differ from the saved list.
    Systems(String),
    /// v5 M1b: a colony save from before the life clock (format 31): its ticks and birth ticks count 1,440-tick
    /// days and calendar-year ages, which this build does not convert.
    LifeClock {
        /// The version in the file.
        found: u32,
    },
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotASave => write!(f, "not a WorldSim save file"),
            Self::Version { found, expected } => {
                write!(
                    f,
                    "save format version {found}, this build reads {expected}"
                )
            }
            Self::Encode(e) => write!(f, "save encode failed: {e}"),
            Self::Decode(e) => write!(f, "save decode failed: {e}"),
            Self::World(e) => write!(f, "save world: {e}"),
            Self::Systems(e) => write!(f, "save systems: {e}"),
            Self::LifeClock { found } => write!(
                f,
                "colony save format {found} predates the life clock (format {LIFE_CLOCK_FORMAT_VERSION}: 1,200-tick days, ages in seasons) and cannot be converted; start a new colony"
            ),
        }
    }
}

impl std::error::Error for SaveError {}

/// The bincode options of every save encoding (body, columns, system state).
fn options() -> impl Options {
    bincode::DefaultOptions::new().with_limit(DECODE_LIMIT)
}

/// Encode `value` with the save options (used by systems for their state).
pub fn encode<T: Serialize + ?Sized>(value: &T) -> Result<Vec<u8>, String> {
    options().serialize(value).map_err(|e| e.to_string())
}

/// Encode `value` with the save options straight into `out` (M1a state hash).
pub fn encode_into<T: Serialize + ?Sized>(
    out: &mut dyn std::io::Write,
    value: &T,
) -> Result<(), String> {
    options()
        .serialize_into(out, value)
        .map_err(|e| e.to_string())
}

/// M1a: receives every part of the saved state, by name, in a fixed order.
pub trait PartVisitor {
    /// One named part.
    fn part<T: Serialize + ?Sized>(&mut self, name: &'static str, value: &T) -> Result<(), String>;
}

/// M1a: every resource-side part a save writes (the world and the system states
/// are separate), without validating or mutating anything. Field names follow
/// [`save`]'s body and tails.
pub fn visit_resource_parts<V: PartVisitor>(
    world: &hecs::World,
    resources: &SimResources,
    visitor: &mut V,
) -> Result<(), String> {
    visitor.part("resources", resources)?;
    visitor.part("steward", &resources.steward)?;
    visitor.part("content_state", &resources.content_state)?;
    visitor.part("mind", &resources.mind)?;
    visitor.part("food", &resources.food)?;
    visitor.part("cultivation", &resources.cultivation)?;
    visitor.part("processing", &resources.processing)?;
    visitor.part("buildings", &resources.colony.buildings)?;
    visitor.part("livestock", &resources.livestock)?;
    visitor.part("neighbour_upper", &knowledge_upper::capture(resources)?)?;
    visitor.part("ore", &resources.ore)?;
    visitor.part("metal", &resources.metal)?;
    visitor.part("growth", &growth::GrowthState::capture(resources))?;
    visitor.part("workshop_last_used", &resources.colony.workshop_last_used)?;
    visitor.part("reputation", &resources.colony.reputation)?;
    visitor.part("housing", &resources.colony.buildings.housing)?;
    visitor.part("wip", &resources.processing.wip)?;
    visitor.part("sleep_spots", &resources.colony.sleep_spots)?;
    visitor.part("made_by", &resources.colony.made_by)?;
    visitor.part("practice_evidence", &resources.colony.practice_evidence)?;
    visitor.part("anchors", &retention::capture(world))?;
    visitor.part("policy", &resources.policy)?;
    if resources.rules.colony.is_some() {
        visitor.part("chieftain", &resources.chieftain)?;
    }
    Ok(())
}

/// Decode a value written by [`encode`]; trailing bytes are an error.
pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, String> {
    options().deserialize(bytes).map_err(|e| e.to_string())
}

/// The body after the header, as written.
#[derive(Serialize)]
struct BodyRef<'a> {
    current_tick: u64,
    resources: &'a SimResources,
    world: &'a world::WorldSave,
    systems: &'a [(String, Vec<u8>)],
    steward: &'a sim_core::colony::steward::StewardState,
    content_state: &'a sim_core::colony::content_state::ContentState,
    mind: &'a sim_core::colony::mind_state::MindState,
    food: &'a sim_core::colony::food::FoodState,
    cultivation: &'a sim_core::colony::cultivation::CultivationState,
    processing: &'a sim_core::colony::processing::ProcessingState,
    buildings: &'a sim_core::colony::building_site::BuildingState,
    livestock: &'a sim_core::colony::livestock::LivestockState,
    neighbour_upper: &'a knowledge_upper::UpperWords,
    ore: &'a sim_core::colony::ore::OreState,
    metal: &'a sim_core::colony::ore::MetalState,
    growth: &'a growth::GrowthState,
    workshop_last_used: &'a std::collections::BTreeMap<sim_core::colony::WorkshopId, u64>,
    reputation: &'a sim_core::colony::reputation::ReputationState,
}

/// The body after the header, as read (same fields, same order).
#[derive(Deserialize)]
struct LegacyBody {
    current_tick: u64,
    resources: sim_engine::legacy_v7::LegacySimResources,
    world: world::WorldSave,
    systems: Vec<(String, Vec<u8>)>,
}

/// The published v7 body has the v6 resource wire layout plus Steward history.
#[derive(Deserialize)]
struct LegacyBodyV7 {
    current_tick: u64,
    resources: sim_engine::legacy_v7::LegacySimResources,
    world: world::WorldSave,
    systems: Vec<(String, Vec<u8>)>,
    steward: legacy_steward::LegacyStewardState,
}

/// Format8 stores the original two sparse content maps, with no illness origins.
#[derive(Deserialize)]
struct LegacyContentStateV8 {
    completed: std::collections::BTreeMap<
        ((u32, u32), sim_core::colony::content_state::CompletedLayer),
        sim_core::colony::content_state::CompletedIdentity,
    >,
    workshop_cutters: std::collections::BTreeMap<u32, sim_core::colony::ItemKind>,
}
impl From<LegacyContentStateV8> for sim_core::colony::content_state::ContentState {
    fn from(old: LegacyContentStateV8) -> Self {
        Self {
            completed: old.completed,
            workshop_cutters: old.workshop_cutters,
            illness_origins: Default::default(),
            tree_material_default: None,
            tree_materials: Default::default(),
        }
    }
}
#[derive(Deserialize)]
struct LegacyBodyV8 {
    current_tick: u64,
    resources: sim_engine::legacy_v7::LegacySimResourcesV8,
    world: world::WorldSave,
    systems: Vec<(String, Vec<u8>)>,
    steward: legacy_steward::LegacyStewardState,
    content_state: LegacyContentStateV8,
}
const LEGACY_V8_BUNDLED_REVISION: &str = "catalog-v1-fnv1a64:12e812cb24fbd015:38733";

/// The identity is decoded before any selected-pack typed IDs in the body.
#[derive(Serialize, Deserialize)]
struct Envelope {
    revision: String,
    payload: Vec<u8>,
}

/// Current body decoded only after the envelope's catalog revision matches.
#[cfg_attr(test, derive(Serialize))]
#[derive(Deserialize)]
struct Body {
    current_tick: u64,
    resources: SimResources,
    world: world::WorldSave,
    systems: Vec<(String, Vec<u8>)>,
    steward: sim_core::colony::steward::StewardState,
    content_state: sim_core::colony::content_state::ContentState,
    mind: sim_core::colony::mind_state::MindState,
    food: sim_core::colony::food::FoodState,
    cultivation: sim_core::colony::cultivation::CultivationState,
    processing: sim_core::colony::processing::ProcessingState,
    buildings: sim_core::colony::building_site::BuildingState,
    livestock: sim_core::colony::livestock::LivestockState,
    #[serde(deserialize_with = "knowledge_upper::deserialize")]
    neighbour_upper: knowledge_upper::UpperWords,
    ore: sim_core::colony::ore::OreState,
    metal: sim_core::colony::ore::MetalState,
}

/// Format24 appends growth without changing any predecessor's nested layouts.
#[cfg_attr(test, derive(Serialize))]
#[derive(Deserialize)]
struct BodyV24 {
    legacy: Body,
    growth: growth::GrowthState,
}

/// Format25 appends workshop last-use ticks and the reputation after the format24 growth tail.
#[cfg_attr(test, derive(Serialize))]
#[derive(Deserialize)]
struct BodyV25 {
    legacy: Body,
    growth: growth::GrowthState,
    workshop_last_used: std::collections::BTreeMap<sim_core::colony::WorkshopId, u64>,
    reputation: sim_core::colony::reputation::ReputationState,
}

/// Format26 appends the HOUSE1 housing state after the format25 tail; the payload is the
/// format25 payload followed by the encoded [`sim_core::colony::household::HousingState`].
#[cfg_attr(test, derive(Serialize))]
#[derive(Deserialize)]
struct BodyV26 {
    legacy: Body,
    growth: growth::GrowthState,
    workshop_last_used: std::collections::BTreeMap<sim_core::colony::WorkshopId, u64>,
    reputation: sim_core::colony::reputation::ReputationState,
    housing: sim_core::colony::household::HousingState,
}

/// Format27 appends the parked crafts after the format26 tail.
#[cfg_attr(test, derive(Serialize))]
#[derive(Deserialize)]
struct BodyV27 {
    legacy: Body,
    growth: growth::GrowthState,
    workshop_last_used: std::collections::BTreeMap<sim_core::colony::WorkshopId, u64>,
    reputation: sim_core::colony::reputation::ReputationState,
    housing: sim_core::colony::household::HousingState,
    wip: Vec<sim_core::colony::processing::CraftWip>,
    sleep_spots: std::collections::BTreeMap<sim_core::components::AgentId, (u32, u32)>,
    made_by: std::collections::BTreeMap<
        sim_core::components::AgentId,
        Vec<(u16, sim_core::colony::ItemKind, u32, u32)>,
    >,
    // Format27 consumed this latch before verifying work. Its value cannot identify a draw.
    _practice_ready: std::collections::BTreeSet<(sim_core::components::AgentId, u8)>,
}

#[cfg_attr(test, derive(Serialize))]
#[derive(Deserialize)]
struct BodyV28 {
    legacy: BodyV27,
    practice_evidence: sim_core::colony::practice::PracticeEvidence,
}

#[cfg_attr(test, derive(Serialize))]
#[derive(Deserialize)]
struct BodyV29 {
    legacy: BodyV28,
    retention: retention::Anchors,
}

#[cfg_attr(test, derive(Serialize))]
#[derive(Deserialize)]
struct BodyV30 {
    legacy: BodyV29,
    policy: sim_core::colony::policy::PlayerPolicy,
}

#[cfg_attr(test, derive(Serialize))]
#[derive(Deserialize)]
struct BodyV32 {
    legacy: BodyV30,
    chieftain: sim_core::colony::chieftain::ChieftainState,
}

/// Exact format12 body, before independently persisted food state.
#[derive(Serialize, Deserialize)]
struct LegacyBodyV12 {
    current_tick: u64,
    resources: sim_engine::legacy_v7::LegacySimResourcesV16,
    world: world::WorldSave,
    systems: Vec<(String, Vec<u8>)>,
    steward: legacy_steward_v14::LegacyStewardStateV14,
    content_state: sim_core::colony::content_state::ContentState,
    mind: sim_core::colony::mind_state::MindState,
}

/// Exact published format11 body, before the explicit mind field.
#[derive(Serialize, Deserialize)]
struct LegacyBodyV11 {
    current_tick: u64,
    resources: sim_engine::legacy_v7::LegacySimResourcesV16,
    world: world::WorldSave,
    systems: Vec<(String, Vec<u8>)>,
    steward: legacy_steward_v14::LegacyStewardStateV14,
    content_state: sim_core::colony::content_state::ContentState,
}

/// Published format10 body, before independent defence state.
#[derive(Deserialize)]
struct LegacyBodyV10 {
    current_tick: u64,
    resources: sim_engine::legacy_v7::LegacySimResourcesV16,
    world: world::WorldSave,
    systems: Vec<(String, Vec<u8>)>,
    steward: legacy_steward::LegacyStewardState,
    content_state: sim_core::colony::content_state::ContentState,
}

/// Save `engine` to bytes. Two saves of one state are byte-identical.
///
/// Takes `&mut` because reading hecs's free list reserves ids; the engine's
/// world is then replaced by the world rebuilt from the saved bytes (see the
/// module docs). On error the engine may hold reserved ids and must be
/// discarded or reloaded.
pub fn save(engine: &mut SimEngine) -> Result<Vec<u8>, SaveError> {
    save_as(engine, FORMAT_VERSION)
}

/// Write the exact format25 layout (no housing tail) of `engine`, as the published predecessor
/// did; used by the HOUSE1 legacy-migration tests and harnesses.
#[doc(hidden)]
pub fn save_format25(engine: &mut SimEngine) -> Result<Vec<u8>, SaveError> {
    save_as(engine, 25)
}

/// Write the exact format29 layout (no player-policy tail) of `engine`; used by the PLAY0a
/// legacy-migration test.
#[doc(hidden)]
pub fn save_format29(engine: &mut SimEngine) -> Result<Vec<u8>, SaveError> {
    save_as(engine, 29)
}

/// Write the exact format26 layout (no parked-craft tail) of `engine`; used by the CONTENT1
/// legacy-migration test.
#[doc(hidden)]
pub fn save_format26(engine: &mut SimEngine) -> Result<Vec<u8>, SaveError> {
    save_as(engine, 26)
}

fn save_as(engine: &mut SimEngine, version: u32) -> Result<Vec<u8>, SaveError> {
    engine
        .resources
        .colony
        .buildings
        .housing
        .validate()
        .map_err(SaveError::Encode)?;
    building_validation::validate(&engine.resources.colony.buildings).map_err(SaveError::Encode)?;
    let command_boundary = engine.current_tick();
    crate::runtime::building_templates::validate_state_at_boundary(
        &engine.world,
        &engine.resources,
        command_boundary,
    )
    .map_err(SaveError::Encode)?;
    mind_validation::validate_at_boundary(&mut engine.resources, command_boundary)
        .map_err(SaveError::Encode)?;
    crate::runtime::food::validate(&engine.world, &engine.resources).map_err(SaveError::Encode)?;
    cultivation_validation::validate(&engine.world, &engine.resources)
        .map_err(SaveError::Encode)?;
    weaving_validation::validate(&engine.resources).map_err(SaveError::Encode)?;
    crate::runtime::livestock::validate_state_at_boundary(
        &engine.world,
        &engine.resources,
        command_boundary,
    )
    .map_err(SaveError::Encode)?;
    crate::runtime::ore::validate_state_at_boundary(&engine.resources)
        .map_err(SaveError::Encode)?;
    growth::validate(&engine.resources).map_err(SaveError::Encode)?;
    let growth = growth::GrowthState::capture(&engine.resources);
    let neighbour_upper = knowledge_upper::capture(&engine.resources).map_err(SaveError::Encode)?;
    let anchors = retention::capture(&engine.world);
    let world = world::capture(&engine.world).map_err(SaveError::World)?;
    let systems = engine.system_states().map_err(SaveError::Systems)?;
    let body = BodyRef {
        current_tick: engine.current_tick(),
        resources: &engine.resources,
        world: &world,
        systems: &systems,
        steward: &engine.resources.steward,
        content_state: &engine.resources.content_state,
        mind: &engine.resources.mind,
        food: &engine.resources.food,
        cultivation: &engine.resources.cultivation,
        processing: &engine.resources.processing,
        buildings: &engine.resources.colony.buildings,
        livestock: &engine.resources.livestock,
        neighbour_upper: &neighbour_upper,
        ore: &engine.resources.ore,
        metal: &engine.resources.metal,
        growth: &growth,
        workshop_last_used: &engine.resources.colony.workshop_last_used,
        reputation: &engine.resources.colony.reputation,
    };
    let mut out = Vec::with_capacity(1 << 20);
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&version.to_le_bytes());
    let catalog = sim_core::colony::content::installed()
        .map_err(|error| SaveError::Encode(error.to_string()))?;
    let mut payload = encode(&body).map_err(SaveError::Encode)?;
    if version >= 26 {
        // Struct fields are concatenated, so the tail is the format25 payload plus this field.
        payload
            .extend(encode(&engine.resources.colony.buildings.housing).map_err(SaveError::Encode)?);
    }
    if version >= 27 {
        payload.extend(encode(&engine.resources.processing.wip).map_err(SaveError::Encode)?);
        payload.extend(encode(&engine.resources.colony.sleep_spots).map_err(SaveError::Encode)?);
        payload.extend(encode(&engine.resources.colony.made_by).map_err(SaveError::Encode)?);
        let legacy_latch = std::collections::BTreeSet::<(sim_core::components::AgentId, u8)>::new();
        payload.extend(encode(&legacy_latch).map_err(SaveError::Encode)?);
    }
    if version >= 28 {
        payload
            .extend(encode(&engine.resources.colony.practice_evidence).map_err(SaveError::Encode)?);
    }
    if version >= 29 {
        payload.extend(encode(&anchors).map_err(SaveError::Encode)?);
    }
    if version >= 30 {
        engine
            .resources
            .policy
            .validate()
            .map_err(SaveError::Encode)?;
        payload.extend(encode(&engine.resources.policy).map_err(SaveError::Encode)?);
    }
    if version >= 32 {
        engine
            .resources
            .chieftain
            .validate()
            .map_err(SaveError::Encode)?;
        payload.extend(encode(&engine.resources.chieftain).map_err(SaveError::Encode)?);
    }
    let envelope = Envelope {
        revision: catalog.revision().to_owned(),
        payload,
    };
    out.extend_from_slice(&encode(&envelope).map_err(SaveError::Encode)?);
    let rebuilt = world::build(&world).map_err(SaveError::World)?;
    let anchor_boundary = command_boundary.max(engine.resources.current_tick);
    retention::restore(&rebuilt, anchor_boundary, Some(anchors)).map_err(SaveError::Encode)?;
    engine.world = rebuilt;
    Ok(out)
}

/// Load an engine saved by [`save`], with the production system list
/// selected from the decoded world rules.
pub fn load(bytes: &[u8]) -> Result<SimEngine, SaveError> {
    load_with(bytes, |engine| {
        let world = if engine.resources.rules.colony.is_some() {
            sim_engine::registration::WorldKind::Colony
        } else {
            sim_engine::registration::WorldKind::Baseline
        };
        crate::register_world_runtime_systems(engine, world);
    })
}

/// [`load`] with a caller-chosen system registration; the registered
/// systems must match the saved list by position and name.
pub fn load_with(
    bytes: &[u8],
    register: impl FnOnce(&mut SimEngine),
) -> Result<SimEngine, SaveError> {
    let encoded = read_header(bytes)?;
    let version = bytes.get(MAGIC.len()..MAGIC.len() + 4);
    let legacy = version == Some(6u32.to_le_bytes().as_slice());
    let legacy_v7 = version == Some(7u32.to_le_bytes().as_slice());
    let legacy_v8 = version == Some(8u32.to_le_bytes().as_slice());
    let legacy_v9 = version == Some(9u32.to_le_bytes().as_slice());
    let legacy_v10 = version == Some(10u32.to_le_bytes().as_slice());
    let legacy_v11 = version == Some(11u32.to_le_bytes().as_slice());
    let legacy_v12 = version == Some(12u32.to_le_bytes().as_slice());
    let legacy_v13 = version == Some(13u32.to_le_bytes().as_slice());
    let legacy_v15 = version == Some(15u32.to_le_bytes().as_slice());
    let legacy_v14 = version == Some(14u32.to_le_bytes().as_slice());
    let legacy_v16 = version == Some(16u32.to_le_bytes().as_slice());
    let legacy_v17 = version == Some(17u32.to_le_bytes().as_slice());
    let source_version =
        u32::from_le_bytes(bytes[8..12].try_into().map_err(|_| SaveError::NotASave)?);
    let legacy_v18 = source_version == 18;
    let legacy_v19 = source_version == 19;
    let legacy_v20 = source_version == 20;
    let legacy_v21 = source_version == 21;
    let legacy_v22 = source_version == 22;
    let legacy_spine = source_version < 18;
    let legacy_items = source_version < 17;
    // Format13 already owns physical food and its FoodDailySystem slot.
    let legacy_food =
        legacy || legacy_v7 || legacy_v8 || legacy_v9 || legacy_v10 || legacy_v11 || legacy_v12;
    if legacy || legacy_v7 || legacy_v8 || legacy_v9 {
        sim_core::colony::content::bootstrap(sim_core::colony::content::BootSelection::Bundled)
            .map_err(|error| SaveError::Decode(error.to_string()))?;
    }
    let mut growth = growth::GrowthState::default();
    let mut retention_anchors = None;
    let mut workshop_last_used = std::collections::BTreeMap::new();
    let mut reputation = sim_core::colony::reputation::ReputationState::default();
    let mut housing = sim_core::colony::household::HousingState::default();
    let mut wip = Vec::new();
    let mut sleep_spots = std::collections::BTreeMap::new();
    let mut made_by = std::collections::BTreeMap::new();
    let mut practice_evidence = sim_core::colony::practice::PracticeEvidence::default();
    let mut policy = sim_core::colony::policy::PlayerPolicy::default();
    let mut chieftain = sim_core::colony::chieftain::ChieftainState::default();
    let mut body: Body = if legacy {
        let old: LegacyBody = decode(encoded).map_err(SaveError::Decode)?;
        Body {
            current_tick: old.current_tick,
            resources: old.resources.into(),
            world: old.world,
            systems: old.systems,
            steward: Default::default(),
            content_state: Default::default(),
            mind: Default::default(),
            food: Default::default(),
            cultivation: Default::default(),
            processing: Default::default(),
            buildings: Default::default(),
            livestock: Default::default(),
            neighbour_upper: Default::default(),
            ore: Default::default(),
            metal: Default::default(),
        }
    } else if legacy_v7 {
        let old: LegacyBodyV7 = decode(encoded).map_err(SaveError::Decode)?;
        Body {
            current_tick: old.current_tick,
            resources: old.resources.into(),
            world: old.world,
            systems: old.systems,
            steward: old.steward.into(),
            content_state: Default::default(),
            mind: Default::default(),
            food: Default::default(),
            cultivation: Default::default(),
            processing: Default::default(),
            buildings: Default::default(),
            livestock: Default::default(),
            neighbour_upper: Default::default(),
            ore: Default::default(),
            metal: Default::default(),
        }
    } else {
        let envelope: Envelope = decode(encoded).map_err(SaveError::Decode)?;
        let catalog = sim_core::colony::content::installed()
            .map_err(|error| SaveError::Decode(error.to_string()))?;
        if legacy_v8 {
            if envelope.revision != LEGACY_V8_BUNDLED_REVISION {
                return Err(SaveError::Decode(format!(
                    "unsupported format8 content revision {}",
                    envelope.revision
                )));
            }
            let old: LegacyBodyV8 = decode(&envelope.payload).map_err(SaveError::Decode)?;
            Body {
                current_tick: old.current_tick,
                resources: old.resources.into(),
                world: old.world,
                systems: old.systems,
                steward: old.steward.into(),
                content_state: old.content_state.into(),
                mind: Default::default(),
                food: Default::default(),
                cultivation: Default::default(),
                processing: Default::default(),
                buildings: Default::default(),
                livestock: Default::default(),
                neighbour_upper: Default::default(),
                ore: Default::default(),
                metal: Default::default(),
            }
        } else if legacy_v9 {
            if envelope.revision != legacy_v9::REVISION {
                return Err(SaveError::Decode(format!(
                    "unsupported format9 content revision {}",
                    envelope.revision
                )));
            }
            let old: legacy_v9::LegacyBodyV9 =
                decode(&envelope.payload).map_err(SaveError::Decode)?;
            Body {
                current_tick: old.current_tick,
                resources: old.resources.into(),
                world: old.world,
                systems: old.systems,
                steward: old.steward.into(),
                content_state: old.content_state.into(),
                mind: Default::default(),
                food: Default::default(),
                cultivation: Default::default(),
                processing: Default::default(),
                buildings: Default::default(),
                livestock: Default::default(),
                neighbour_upper: Default::default(),
                ore: Default::default(),
                metal: Default::default(),
            }
        } else {
            // These predecessors receive schema/system migrations only after
            // their exact published revision and identity prefixes authenticate.
            // A current revision on an old header does not identify an old body.
            let catalog_accepted = if legacy_v22 {
                legacy_metal_v22::accepts_catalog(&envelope.revision, catalog)?
            } else if legacy_v21 {
                legacy_ore_v21::accepts_catalog(&envelope.revision, catalog)?
            } else if legacy_v20 {
                legacy_livestock_v20::accepts_catalog(&envelope.revision, catalog)?
            } else if legacy_v19 {
                legacy_knowledge_v19::accepts_catalog(&envelope.revision, catalog)?
            } else {
                envelope.revision == catalog.revision()
                    || (source_version < 29
                        && catalog.legacy_retention_revision() == Some(envelope.revision.as_str()))
                    || (legacy_food && food_catalog::accepts(&envelope.revision, catalog)?)
                    || ((legacy_v13 || legacy_v14 || legacy_v15)
                        && cultivation_catalog::accepts(&envelope.revision, catalog)?)
                    || (legacy_v16
                        && legacy_weaving_v16::accepts_catalog(&envelope.revision, catalog)?)
                    || (legacy_v17
                        && legacy_spine_v17::accepts_catalog(&envelope.revision, catalog)?)
                    || (legacy_v18
                        && legacy_buildings_v18::accepts_catalog(&envelope.revision, catalog)?)
                    || (source_version == 23
                        && (legacy_bronze_v23::accepts_catalog(&envelope.revision, catalog)?
                            || legacy_growth_v23::accepts_catalog(&envelope.revision, catalog)?))
            };
            if !catalog_accepted {
                return Err(SaveError::Decode(format!(
                    "save content revision {} does not match installed {}",
                    envelope.revision,
                    catalog.revision()
                )));
            }
            if legacy_v10 {
                let old: LegacyBodyV10 = decode(&envelope.payload).map_err(SaveError::Decode)?;
                Body {
                    current_tick: old.current_tick,
                    resources: old.resources.into(),
                    world: old.world,
                    systems: old.systems,
                    steward: old.steward.into(),
                    content_state: old.content_state,
                    mind: Default::default(),
                    food: Default::default(),
                    cultivation: Default::default(),
                    processing: Default::default(),
                    buildings: Default::default(),
                    livestock: Default::default(),
                    neighbour_upper: Default::default(),
                    ore: Default::default(),
                    metal: Default::default(),
                }
            } else if legacy_v11 {
                let old: LegacyBodyV11 = decode(&envelope.payload).map_err(SaveError::Decode)?;
                Body {
                    current_tick: old.current_tick,
                    resources: old.resources.into(),
                    world: old.world,
                    systems: old.systems,
                    steward: old.steward.into(),
                    content_state: old.content_state,
                    mind: Default::default(),
                    food: Default::default(),
                    cultivation: Default::default(),
                    processing: Default::default(),
                    buildings: Default::default(),
                    livestock: Default::default(),
                    neighbour_upper: Default::default(),
                    ore: Default::default(),
                    metal: Default::default(),
                }
            } else if legacy_v12 {
                let old: LegacyBodyV12 = decode(&envelope.payload).map_err(SaveError::Decode)?;
                Body {
                    current_tick: old.current_tick,
                    resources: old.resources.into(),
                    world: old.world,
                    systems: old.systems,
                    steward: old.steward.into(),
                    content_state: old.content_state,
                    mind: old.mind,
                    food: Default::default(),
                    cultivation: Default::default(),
                    processing: Default::default(),
                    buildings: Default::default(),
                    livestock: Default::default(),
                    neighbour_upper: Default::default(),
                    ore: Default::default(),
                    metal: Default::default(),
                }
            } else if legacy_v13 {
                let old: legacy_food_v13::LegacyBodyV13 =
                    decode(&envelope.payload).map_err(SaveError::Decode)?;
                old.into()
            } else if legacy_v22 {
                legacy_metal_v22::decode_body(&envelope.payload)?
            } else if legacy_v21 {
                legacy_ore_v21::decode_body(&envelope.payload)?
            } else if legacy_v19 || legacy_v20 {
                legacy_livestock_v20::decode_body(&envelope.payload)?
            } else if legacy_v18 {
                legacy_buildings_v18::decode_body(&envelope.payload)?
            } else if legacy_v17 {
                legacy_spine_v17::decode_body(&envelope.payload)?
            } else if legacy_v16 {
                legacy_weaving_v16::decode_body(&envelope.payload)?
            } else if legacy_v15 {
                legacy_cultivation_v15::decode_body(&envelope.payload)?
            } else if legacy_v14 {
                legacy_steward_v14::decode_published_v14(&envelope.payload)?
            } else if source_version < 24 {
                decode(&envelope.payload).map_err(SaveError::Decode)?
            } else if source_version == 24 {
                let old: BodyV24 = decode(&envelope.payload).map_err(SaveError::Decode)?;
                growth = old.growth;
                old.legacy
            } else if source_version == 25 {
                let old: BodyV25 = decode(&envelope.payload).map_err(SaveError::Decode)?;
                growth = old.growth;
                workshop_last_used = old.workshop_last_used;
                reputation = old.reputation;
                old.legacy
            } else if source_version == 26 {
                let old: BodyV26 = decode(&envelope.payload).map_err(SaveError::Decode)?;
                growth = old.growth;
                workshop_last_used = old.workshop_last_used;
                reputation = old.reputation;
                housing = old.housing;
                old.legacy
            } else {
                let current = if source_version == 27 {
                    // Preserve the historical aggregates. They cannot reconstruct individual events.
                    decode(&envelope.payload).map_err(SaveError::Decode)?
                } else {
                    let current: BodyV28 = if source_version == 28 {
                        decode(&envelope.payload).map_err(SaveError::Decode)?
                    } else {
                        let current: BodyV29 = if source_version == 29 {
                            decode(&envelope.payload).map_err(SaveError::Decode)?
                        } else {
                            let current: BodyV30 = if source_version < 32 {
                                decode(&envelope.payload).map_err(SaveError::Decode)?
                            } else {
                                let current: BodyV32 =
                                    decode(&envelope.payload).map_err(SaveError::Decode)?;
                                chieftain = current.chieftain;
                                current.legacy
                            };
                            policy = current.policy;
                            current.legacy
                        };
                        retention_anchors = Some(current.retention);
                        current.legacy
                    };
                    practice_evidence = current.practice_evidence;
                    current.legacy
                };
                growth = current.growth;
                workshop_last_used = current.workshop_last_used;
                reputation = current.reputation;
                housing = current.housing;
                wip = current.wip;
                sleep_spots = current.sleep_spots;
                made_by = current.made_by;
                current.legacy
            }
        }
    };
    let mut resources = body.resources;
    resources.steward = body.steward;
    resources.content_state = body.content_state;
    resources.mind = body.mind;
    resources.food = body.food;
    resources.cultivation = body.cultivation;
    resources.processing = body.processing;
    resources.processing.wip = wip;
    resources.colony.sleep_spots = sleep_spots;
    resources.colony.made_by = made_by;
    resources.colony.practice_evidence = practice_evidence;
    policy.validate().map_err(SaveError::Decode)?;
    resources.policy = policy;
    chieftain.validate().map_err(SaveError::Decode)?;
    resources.chieftain = chieftain;
    resources.colony.buildings = body.buildings;
    growth.restore(&mut resources);
    growth::validate(&resources).map_err(SaveError::Decode)?;
    if let Some((id, _)) = workshop_last_used.iter().find(|(id, tick)| {
        !resources.colony.workshops.contains_key(id) || **tick > body.current_tick
    }) {
        return Err(SaveError::Decode(format!(
            "workshop last-use for {id} names no workshop or a future tick"
        )));
    }
    resources.colony.workshop_last_used = workshop_last_used;
    if let Some(data) = sim_core::colony::reputation::data() {
        reputation.validate(data).map_err(SaveError::Decode)?;
    }
    resources.colony.reputation = reputation;
    resources.livestock = body.livestock;
    crate::runtime::livestock::rebuild_product_cache(&mut resources);
    resources.ore = body.ore;
    resources.metal = body.metal;
    knowledge_upper::restore(&mut resources, body.neighbour_upper).map_err(SaveError::Decode)?;
    crate::runtime::ore::validate_state_at_boundary(&resources).map_err(SaveError::Decode)?;
    crate::runtime::ore::validate_metal_at_boundary(&resources).map_err(SaveError::Decode)?;
    building_validation::validate(&resources.colony.buildings).map_err(SaveError::Decode)?;
    if legacy
        || legacy_v7
        || legacy_v8
        || legacy_v9
        || legacy_v10
        || legacy_v11
        || legacy_v12
        || legacy_v13
        || legacy_v14
        || legacy_v15
    {
        resources
            .cultivation
            .drying_origins
            .resize(resources.food.pending_drying.len(), Default::default());
    }
    mind_validation::validate_at_boundary(&mut resources, body.current_tick)
        .map_err(SaveError::Decode)?;
    if legacy || legacy_v7 || legacy_v8 || legacy_v9 {
        legacy_v9::migrate_trees(&mut resources).map_err(SaveError::Decode)?;
    }
    content_validation::validate(&resources).map_err(SaveError::Decode)?;
    weaving_validation::validate(&resources).map_err(SaveError::Decode)?;
    resources.material_blocking_cache = MaterialBlockingCache::build(&resources.material_registry);
    // M3: the colony's cost map is derived (not saved); build it now so a
    // command applied before the first tick sees the same regions as an
    // uninterrupted run (code review M-1).
    crate::runtime::nav::ensure(&mut resources);
    if legacy_items {
        body.world.migrate_items_v16().map_err(SaveError::World)?;
    }
    if legacy_spine {
        body.world.migrate_spine_v17().map_err(SaveError::World)?;
    }
    if (18..=20).contains(&source_version) {
        body.world
            .migrate_livestock_skills_v20()
            .map_err(SaveError::World)?;
    }
    if (21..=22).contains(&source_version) {
        body.world
            .migrate_mining_skills_v22()
            .map_err(SaveError::World)?;
    }
    // v5 M1b: refuse a pre-life-clock colony save before building anything from it.
    if source_version < LIFE_CLOCK_FORMAT_VERSION && resources.rules.colony.is_some() {
        return Err(SaveError::LifeClock {
            found: source_version,
        });
    }
    let mut world = world::build(&body.world).map_err(SaveError::World)?;
    let anchor_boundary = body.current_tick.max(resources.current_tick);
    retention::restore(&world, anchor_boundary, retention_anchors).map_err(SaveError::Decode)?;
    if legacy_food && resources.rules.colony.is_some() {
        crate::runtime::food::migration::migrate_legacy(&mut world, &mut resources)
            .map_err(SaveError::Decode)?;
        crate::runtime::settlement::fission::migrate_pending_food(
            &world,
            &mut resources,
            &mut body.systems,
        )
        .map_err(SaveError::Decode)?;
    }
    crate::runtime::food::validate(&world, &resources).map_err(SaveError::Decode)?;
    cultivation_validation::validate(&world, &resources).map_err(SaveError::Decode)?;
    content_validation::validate_illness(&resources, &world).map_err(SaveError::Decode)?;
    crate::runtime::building_templates::validate_state_at_boundary(
        &world,
        &resources,
        body.current_tick,
    )
    .map_err(SaveError::Decode)?;
    crate::runtime::livestock::validate_state_at_boundary(&world, &resources, body.current_tick)
        .map_err(SaveError::Decode)?;
    crate::runtime::building_templates::associate_rooms(&mut resources);
    if source_version < 26 {
        // HOUSE1: rule-1 founding and chronicle dates; no events, baseline untouched.
        crate::runtime::housing::migrate(&world, &mut resources);
    } else {
        housing.validate().map_err(SaveError::Decode)?;
        if resources.rules.colony.is_none()
            && housing != sim_core::colony::household::HousingState::default()
        {
            return Err(SaveError::Decode(
                "baseline save holds housing state".into(),
            ));
        }
        if let Some(house) = housing
            .houses
            .keys()
            .find(|house| !resources.colony.buildings.sites.contains_key(&house.0))
        {
            return Err(SaveError::Decode(format!(
                "house {} names no building site",
                house.0
            )));
        }
        if let Some(house) = housing.ownership.keys().find(|house| {
            resources
                .colony
                .buildings
                .sites
                .get(&house.0)
                .is_none_or(|site| !crate::runtime::housing::is_dwelling(site))
        }) {
            return Err(SaveError::Decode(format!(
                "owned house {} is not a dwelling",
                house.0
            )));
        }
        // Members are living agents, or people the chronicle closed since the last housing
        // boundary (a death between 20:00 passes is pruned at the next one).
        let living: std::collections::BTreeSet<_> = world
            .query::<&sim_core::components::Agent>()
            .iter()
            .map(|(_, agent)| agent.id)
            .collect();
        if let Some(member) = housing
            .households
            .values()
            .flat_map(|household| household.members.iter())
            .find(|id| !living.contains(id) && resources.chronicle.person(**id).is_none())
        {
            return Err(SaveError::Decode(format!(
                "household member {member} is no known person"
            )));
        }
        resources.colony.buildings.housing = housing;
    }
    let mut engine = SimEngine::new(1, 1, MaterialRegistry::new());
    let legacy_colony_brain =
        resources.rules.colony.is_some() && resources.mind.policy_source.is_none();
    // Registration must see saved policy/history and retain any legacy initialization.
    std::mem::swap(&mut engine.resources, &mut resources);
    register(&mut engine);
    std::mem::swap(&mut engine.resources, &mut resources);
    let registered = engine.system_states().map_err(SaveError::Systems)?;
    insert_legacy_systems(
        &mut body.systems,
        &registered,
        LegacySystemAdditions {
            steward: legacy,
            defence: legacy || legacy_v7 || legacy_v8 || legacy_v9 || legacy_v10,
            food: legacy_food && resources.rules.colony.is_some(),
            buildings: source_version <= 18 && resources.rules.colony.is_some(),
            livestock: source_version <= 20 && resources.rules.colony.is_some(),
            ore: source_version <= 21 && resources.rules.colony.is_some(),
            paths: source_version < 24 && resources.rules.colony.is_some(),
            diagnosis: true, // M-READ: always add presentation-only systems
        },
    )?;
    if legacy_colony_brain {
        let registered = engine.system_states().map_err(SaveError::Systems)?;
        migrate_colony_decision_slot(&mut body.systems, &registered)?;
    }
    engine
        .install_saved(world, resources, body.current_tick, &body.systems)
        .map_err(SaveError::Systems)?;
    Ok(engine)
}

/// Explicit additions for the known source formats, never arbitrary reconciliation.
struct LegacySystemAdditions {
    steward: bool,
    defence: bool,
    food: bool,
    /// Known colony-only building slot introduced in format19.
    buildings: bool,
    /// Authenticated predecessor colony-only slot introduced in format21.
    livestock: bool,
    /// Authenticated predecessor colony-only slot introduced in format22.
    ore: bool,
    /// Format24 colony-only path decay and dwelling growth slots.
    paths: bool,
    /// M-READ: presentation-only diagnosis and requests systems (no saved state).
    diagnosis: bool,
}

fn insert_legacy_systems(
    saved: &mut Vec<(String, Vec<u8>)>,
    registered: &[(String, Vec<u8>)],
    additions: LegacySystemAdditions,
) -> Result<(), SaveError> {
    // All additions share registration order: inserting a later slot first
    // would displace it when an earlier new slot is subsequently inserted.
    for (index, (name, state)) in registered.iter().enumerate() {
        let insert = match name.as_str() {
            "StewardSystem" => additions.steward,
            "StewardDefenceSystem" => additions.defence,
            "FoodDailySystem" => additions.food,
            "BuildingTemplateSystem" => additions.buildings,
            "LivestockSystem" => additions.livestock,
            "OreDiscoverySystem" => additions.ore,
            "PathDaySystem" | "HouseGrowthSystem" => additions.paths,
            "DiagnosisSystem" | "RequestsSystem" => additions.diagnosis,
            _ => false,
        };
        if !insert {
            continue;
        }
        let already_present = saved.iter().any(|entry| entry.0 == *name);
        if already_present {
            // Presentation-only systems may already exist in current-format saves.
            match name.as_str() {
                "DiagnosisSystem" | "RequestsSystem" => continue,
                _ => {
                    return Err(SaveError::Systems(format!(
                        "invalid legacy {name} insertion slot"
                    )))
                }
            }
        }
        if index > saved.len() {
            return Err(SaveError::Systems(format!(
                "invalid legacy {name} insertion slot"
            )));
        }
        saved.insert(index, (name.clone(), state.clone()));
    }
    Ok(())
}

/// Only the known empty legacy lifecycle slot may change; all other slots stay exact.
fn migrate_colony_decision_slot(
    saved: &mut [(String, Vec<u8>)],
    registered: &[(String, Vec<u8>)],
) -> Result<(), SaveError> {
    if !registered.iter().any(|entry| entry.0 == "ColonyMindSystem") {
        return Ok(());
    }
    if saved.len() != registered.len() {
        return Err(SaveError::Systems(
            "legacy colony system count mismatch".into(),
        ));
    }
    let mut replacement = None;
    for (index, (old, new)) in saved.iter().zip(registered).enumerate() {
        if old.0 == new.0 {
            continue;
        }
        if old.0 != "AgentDecisionSystem"
            || new.0 != "ColonyMindSystem"
            || !old.1.is_empty()
            || !new.1.is_empty()
            || replacement.is_some()
        {
            return Err(SaveError::Systems(
                "legacy colony decision slot mismatch".into(),
            ));
        }
        replacement = Some(index);
    }
    let index = replacement.ok_or_else(|| {
        SaveError::Systems("colony mind system has no saved policy or legacy decision slot".into())
    })?;
    saved[index].0.clone_from(&registered[index].0);
    Ok(())
}

/// Check the magic and the version; the body follows.
fn read_header(bytes: &[u8]) -> Result<&[u8], SaveError> {
    let (magic, rest) = bytes
        .split_at_checked(MAGIC.len())
        .ok_or(SaveError::NotASave)?;
    if magic != MAGIC {
        return Err(SaveError::NotASave);
    }
    let (version, body) = rest.split_at_checked(4).ok_or(SaveError::NotASave)?;
    let mut word = [0u8; 4];
    word.copy_from_slice(version);
    let found = u32::from_le_bytes(word);
    if found != FORMAT_VERSION
        && found != 6
        && found != 7
        && found != 8
        && found != 9
        && found != 10
        && found != 11
        && found != 12
        && found != 13
        && found != 14
        && found != 15
        && found != 16
        && found != 17
        && found != 18
        && found != 19
        && found != 20
        && found != 21
        && found != 22
        && found != 23
        && found != 24
        && found != 25
        && found != 26
        && found != 27
        && found != 28
        && found != 29
        && found != 30
        && found != 31
    {
        return Err(SaveError::Version {
            found,
            expected: FORMAT_VERSION,
        });
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn envelope_revision_is_checked_before_invalid_payload() {
        sim_core::colony::content::bootstrap(sim_core::colony::content::BootSelection::Bundled)
            .expect("bundled catalog");
        let envelope = Envelope {
            revision: "foreign-catalog".into(),
            payload: vec![255],
        };
        let mut bytes = MAGIC.to_vec();
        bytes.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
        bytes.extend(encode(&envelope).expect("encode envelope"));
        let error = load(&bytes).err().expect("wrong catalog must fail");
        assert!(matches!(error, SaveError::Decode(ref message)
            if message.contains("does not match installed")));
    }

    #[test]
    fn legacy_v8_revision_allowlist_precedes_payload_decoding() {
        sim_core::colony::content::bootstrap(sim_core::colony::content::BootSelection::Bundled)
            .expect("bundled catalog");
        for revision in ["unknown-v8-pack", LEGACY_V8_BUNDLED_REVISION] {
            let envelope = Envelope {
                revision: revision.into(),
                payload: vec![255],
            };
            let mut bytes = MAGIC.to_vec();
            bytes.extend_from_slice(&8u32.to_le_bytes());
            bytes.extend(encode(&envelope).expect("envelope"));
            let error = load(&bytes).err().expect("invalid save").to_string();
            assert_eq!(
                error.contains("unsupported format8 content revision"),
                revision != "catalog-v1-fnv1a64:12e812cb24fbd015:38733"
            );
        }
    }

    #[test]
    fn numeric_recipe_slots_reject_unregistered_codes() {
        use sim_core::colony::content_state::{deserialize_craft_quality, deserialize_recipe_code};
        use std::collections::BTreeMap;

        #[derive(Deserialize)]
        struct RecipeSlot(#[serde(deserialize_with = "deserialize_recipe_code")] u32);
        #[derive(Deserialize)]
        struct Quality(
            #[serde(deserialize_with = "deserialize_craft_quality")]
            BTreeMap<(u64, u32), (u64, u64)>,
        );

        let catalog =
            sim_core::colony::content::bootstrap(sim_core::colony::content::BootSelection::Bundled)
                .expect("bundled catalog");
        let known = catalog.recipes().next().expect("bundled recipe").id.code();
        assert_eq!(
            decode::<RecipeSlot>(&encode(&known).expect("encode"))
                .expect("known code")
                .0,
            known
        );
        assert!(decode::<RecipeSlot>(&encode(&u32::MAX).expect("encode")).is_err());
        let quality = BTreeMap::from([((7u64, known), (9u64, 11u64))]);
        assert_eq!(
            decode::<Quality>(&encode(&quality).expect("encode"))
                .expect("known quality")
                .0,
            quality
        );
        let unknown = BTreeMap::from([((7u64, u32::MAX), (9u64, 11u64))]);
        assert!(decode::<Quality>(&encode(&unknown).expect("encode")).is_err());
    }

    #[test]
    fn pre_life_clock_colony_saves_are_refused_and_baseline_saves_load() {
        // v5 M1b: format 31 marks the life clock; a colony save labelled 30 is refused with a clear message.
        let generated = crate::worldgen::build_world_with(
            &crate::worldgen::WorldGenConfig::colony(7),
            sim_core::rules::WorldRules::colony(7),
        );
        let mut colony = SimEngine::new(1, 1, sim_core::MaterialRegistry::new());
        colony.world = generated.world;
        colony.resources = generated.resources;
        let mut bytes = save(&mut colony).expect("colony save");
        assert!(!matches!(
            load_with(&bytes, |_| {}),
            Err(SaveError::LifeClock { .. })
        ));
        bytes = save_as(&mut colony, 30).expect("format30 colony save");
        let refused = load_with(&bytes, |_| {}).err().expect("refused");
        assert_eq!(refused, SaveError::LifeClock { found: 30 });
        assert_eq!(
            refused.to_string(),
            "colony save format 30 predates the life clock (format 31: 1,200-tick days, ages in seasons) and cannot be converted; start a new colony"
        );

        let mut baseline = SimEngine::new(4, 4, sim_core::MaterialRegistry::new());
        let old = save_as(&mut baseline, 30).expect("format30 baseline save");
        assert!(
            load_with(&old, |_| {}).is_ok(),
            "a baseline format-30 save still loads"
        );
    }

    #[test]
    fn header_checks_magic_and_version() {
        assert_eq!(read_header(b"WORLD"), Err(SaveError::NotASave));
        assert_eq!(read_header(b"XORLDSIM\x01\0\0\0"), Err(SaveError::NotASave));
        let mut other = MAGIC.to_vec();
        other.extend_from_slice(&(FORMAT_VERSION + 1).to_le_bytes());
        assert_eq!(
            read_header(&other),
            Err(SaveError::Version {
                found: FORMAT_VERSION + 1,
                expected: FORMAT_VERSION
            })
        );
        let mut ok = MAGIC.to_vec();
        ok.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
        ok.push(7);
        assert_eq!(read_header(&ok), Ok(&[7u8][..]));
    }
    #[test]
    fn format9_rejects_nonallowlisted_revision_before_decoding_body() {
        let envelope = Envelope {
            revision: "unregistered-old-pack".into(),
            payload: vec![255],
        };
        let mut bytes = MAGIC.to_vec();
        bytes.extend_from_slice(&9u32.to_le_bytes());
        bytes.extend_from_slice(&encode(&envelope).expect("envelope"));
        let error = load(&bytes).err().expect("unknown legacy revision");
        assert!(
            error
                .to_string()
                .contains("unsupported format9 content revision"),
            "{error}"
        );
    }
    #[test]
    fn allowlisted_format9_revision_reaches_and_rejects_malformed_body() {
        let envelope = Envelope {
            revision: legacy_v9::REVISION.into(),
            payload: vec![255],
        };
        let mut bytes = MAGIC.to_vec();
        bytes.extend_from_slice(&9u32.to_le_bytes());
        bytes.extend_from_slice(&encode(&envelope).expect("envelope"));
        let error = load(&bytes).err().expect("malformed legacy body");
        assert!(matches!(error, SaveError::Decode(_)));
        assert!(
            !error
                .to_string()
                .contains("unsupported format9 content revision"),
            "{error}"
        );
    }
}

#[cfg(test)]
mod cultivation_tests;

#[cfg(test)]
mod weaving_tests;

#[cfg(test)]
#[test]
fn format27_keeps_work_totals_without_inventing_discovery_events() {
    use sim_core::colony::ItemKind;

    sim_core::colony::content::bootstrap(sim_core::colony::content::BootSelection::Bundled)
        .expect("bundle");
    let mut engine = SimEngine::new(4, 4, sim_core::MaterialRegistry::new());
    let pot = ItemKind::from_name("raw_pot").expect("raw pot");
    engine
        .resources
        .colony
        .made_by
        .insert(3, vec![(0, pot, 2, 0)]);
    let bytes = save_as(&mut engine, 27).expect("format 27");
    let mut envelope: Envelope = decode(&bytes[12..]).expect("envelope");
    let mut body: BodyV27 = decode(&envelope.payload).expect("format 27 body");
    body._practice_ready.insert((3, 7));
    envelope.payload = encode(&body).expect("legacy practice latch");
    let mut legacy = bytes[..12].to_vec();
    legacy.extend(encode(&envelope).expect("envelope"));

    let mut restored = load_with(&legacy, |_| {}).expect("old save loads");
    assert_eq!(
        restored.resources.colony.made_by,
        engine.resources.colony.made_by
    );
    let evidence = &restored.resources.colony.practice_evidence;
    assert!(evidence.events(3).is_empty());
    assert_eq!(evidence.generation(3, 7), 0);
    let bytes = save(&mut restored).expect("upgrade");
    assert_eq!(bytes[8..12], FORMAT_VERSION.to_le_bytes());
    assert_eq!(
        save(&mut load_with(&bytes, |_| {}).expect("reload upgraded save")).expect("resave"),
        bytes
    );
}

#[cfg(test)]
#[test]
fn format28_rebases_current_proficiency_and_format29_preserves_the_tick_anchor() {
    use sim_core::colony::knowledge::{id, Knowledge, Source};
    use sim_core::components::Agent;

    sim_core::colony::content::bootstrap(sim_core::colony::content::BootSelection::Bundled)
        .expect("bundle");
    let mut engine = SimEngine::new(4, 4, sim_core::MaterialRegistry::new());
    let node = id("hafting").expect("hafting");
    let mut knowledge = Knowledge::default();
    knowledge.set(node, 403, Source::Seeded, 0);
    engine.world.spawn((Agent { id: 1 }, knowledge));
    for _ in 0..80 {
        engine.tick();
    }
    let legacy = save_as(&mut engine, 28).expect("format 28");
    let mut envelope: Envelope = decode(&legacy[12..]).expect("envelope");
    let catalog = sim_core::colony::content::installed().expect("catalog");
    envelope.revision = catalog
        .legacy_retention_revision()
        .expect("legacy revision")
        .to_owned();
    let mut bytes = legacy[..12].to_vec();
    bytes.extend(encode(&envelope).expect("legacy envelope"));

    let mut restored = load_with(&bytes, |_| {}).expect("format 28 loads");
    let tick = restored.current_tick();
    let anchor = |engine: &SimEngine| {
        let mut query = engine.world.query::<&Knowledge>();
        let (_, k) = query.iter().next().expect("restored knowledge");
        k.get(node).expect("restored node").anchor()
    };
    assert_eq!(anchor(&restored).tick, tick);
    assert_eq!(anchor(&restored).proficiency, 403);
    let current = save(&mut restored).expect("format 29");
    assert_eq!(
        anchor(&load_with(&current, |_| {}).expect("format 29 loads")),
        anchor(&restored)
    );
}
