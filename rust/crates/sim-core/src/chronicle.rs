//! Pass 19: the chronicle — an append-only record of every life and every
//! village, plus a person table that outlives death.
//!
//! The chronicle is **write-only for the simulation**: systems append to it,
//! and nothing that decides behaviour reads it (the only reads on the write
//! side are [`Chronicle::ensure_person`] / [`Chronicle::close_person`] looking
//! up the person table, and [`Chronicle::has_founding_member`], which only
//! shapes which entry is written). It uses no draws, never touches the causal
//! log or event ids, and is recorded in every scene. Probes and the bridge
//! read it.
/// Readers for the frozen format6/7 Chronicle wire layout.
pub mod legacy_v7;

use std::collections::BTreeMap;

use crate::components::{AgentId, SettlementId};

/// What a [`ChronicleEntry`] records. Discriminants are stable (`as_u8`).
#[repr(u8)]
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum ChronicleKind {
    /// subject = child, other = mother, third = father, settlement; cause 0
    /// couple / 1 fallback parents.
    Born = 0,
    /// subject; settlement — an original camp (a settlement formed with no
    /// fission behind it).
    FoundingMember = 1,
    /// subject = the woman, other = the man, settlement; value = familiarity
    /// in permille.
    Paired = 2,
    /// subject (the `Child` stage ended).
    CameOfAge = 3,
    /// subject (the `Elder` stage began).
    BecameElder = 4,
    /// subject; settlement = the parent; other = the group leader; cause =
    /// [`DepartCause`]; value = fission id.
    Departed = 5,
    /// subject; settlement = the parent; value = fission id.
    DepartureCancelled = 6,
    /// subject; settlement = the daughter; settlement2 = the parent; value =
    /// fission id.
    Settled = 7,
    /// subject; settlement; cause 0 from no roster / 1 from another roster /
    /// 3 present when a daughter formed.
    Joined = 8,
    /// subject; settlement; cause 0 remnant dissolved / 2 roster change
    /// (exclusivity or proximity).
    LeftSettlement = 9,
    /// subject = the survivor; other = the deceased partner.
    Widowed = 10,
    /// subject; settlement = last roster, if any; cause =
    /// `DeathReason::as_u8`; value = age in ticks (−1 without `Life`); other =
    /// `Kin.partner` as recorded (a partner who died earlier stays set until
    /// the next pairing minute).
    Died = 11,
    /// no subject; settlement; value = founding member count.
    SettlementFormed = 12,
    /// no subject; settlement = parent; value = fission id; other = leader.
    FissionStarted = 13,
    /// no subject; settlement = daughter; settlement2 = parent; value =
    /// fission id.
    DaughterFounded = 14,
    /// no subject; settlement = parent; value = fission id.
    FissionCancelled = 15,
    /// no subject; settlement; cause 0 empty / 1 remnant merge.
    SettlementDissolved = 16,
    /// Pass 20: subject = the porter; settlement = the sender, settlement2 =
    /// the receiver; cause 0 aid food / 1 aid wood / 2 exchange food / 3
    /// exchange wood; value = units carried. One entry per porter.
    PorterDeparted = 17,
    /// Pass 20: subject = the porter; settlement = the receiver, settlement2
    /// = the sender; cause as `PorterDeparted`, value = units delivered; a
    /// porter that turned back: cause 10 + the departure cause, value 0.
    PorterDelivered = 18,
    /// Pass 20: subject = forager a (the one picking up), other = forager b
    /// (its rival); settlement = a's village, settlement2 = b's; cause 0;
    /// value = the relation after the quarrel.
    Quarrel = 19,
    /// Pass 20: no subject; settlement = the lower id, settlement2 = the
    /// higher; cause 0; value = the relation.
    VillagesEstranged = 20,
    /// Pass 20: no subject; settlement = the lower id, settlement2 = the
    /// higher; cause 0; value = the relation.
    VillagesReconciled = 21,
    /// M1: no subject; settlement = the hut's owner; subject, other, third = the
    /// first three builders by AgentId (those working at completion); value =
    /// how many built at completion; cause 0.
    HutBuilt = 22,
    /// M3: no subject; settlement = the room's nearest settlement; cause = the
    /// room's role code (`RoomRole::code`); value = the room id. Once per room.
    RoomFormed = 23,
    /// M4: subject = the person whose tool broke; cause = the tool's
    /// `ItemKind::code`; value = the uses it lasted. The tool is used up.
    ToolBroke = 24,
    /// M4: subject = the learner, other = the teacher (none for talk); cause =
    /// the channel (`knowledge::Source::code`: 2 oral, 3 observed, 4
    /// apprenticed); value = the knowledge node id. Logged when an
    /// apprenticeship makes the learner a practitioner.
    KnowledgeLearned = 25,
    /// M4: subject = the discoverer; value = the knowledge node id.
    KnowledgeDiscovered = 26,
    /// M4: subject = the one person left who holds it; value = the node id.
    KnowledgeAtRisk = 27,
    /// M4: subject = the last holder (when known); value = the node id.
    KnowledgeLost = 28,
    /// M5: no subject (illness: the first sick person); cause = the pressure's
    /// `PressureKind::code`; value = its intensity (wolves; extra days).
    PressureBegan = 29,
    /// M5: cause = the pressure's kind code; value = deaths while it was
    /// active; third-party detail (items lost, work days) in the storyteller's
    /// history. The cause side table points at its `PressureBegan`.
    PressureEnded = 30,
    /// M5: subject = the hunter; cause = the animal kind code (1 deer, 0 wolf);
    /// value = meat dropped.
    Hunted = 31,
    /// M5: subject = the one who struck first, other = the other; cause =
    /// 1 + the quarrel cause code; value = damage dealt. A fight after a quarrel.
    Fight = 32,
    /// M5: subject; value = the three largest negative mood modifier codes
    /// (`code1 | code2 << 8 | code3 << 16`); cause = their count.
    Breakdown = 33,
    /// M5: subject; cause 0 drafted by the player, 1 undrafted by the player,
    /// 2 undrafted itself at a critical need.
    Drafted = 34,
    /// M5: subject = the person who struck the killing blow (none if no person);
    /// value = the wolves of the pack still alive.
    WolfKilled = 35,
    /// M5: subject = the sick person; other = who passed it on (none: the
    /// storyteller's illness).
    Sick = 36,
    /// M5: subject = the person recovered.
    Recovered = 37,
    /// M5.5 (ADR 0031): a migrant wave reached the hearth; no subject; cause = the neighbour id; value =
    /// `wave << 8 | count` (the wave number and its people).
    MigrantsArrived = 38,
    /// M5.5: a wave was accepted and joined; subject = its first person; cause = the neighbour id; value =
    /// `wave << 8 | count`.
    MigrantsJoined = 39,
    /// M5.5: a wave left without joining; no subject; cause = the neighbour id; value =
    /// `reason << 24 | wave << 8 | count` (reason 0 declined by the player, 1 unanswered within a day).
    MigrantsDeclined = 40,
    /// M5.5 (ADR 0032): a caravan reached the hearth; cause = the neighbour id; value = the caravan number.
    TraderArrived = 41,
    /// M5.5: a trade (or a gift) was made; cause = the neighbour id; value = `give_value << 16 | take_value`
    /// (each at most 65,535, after the traders' 80 % / 120 %).
    Traded = 42,
    /// M5.5: a caravan left; cause = the neighbour id; value = the caravan number.
    TraderLeft = 43,
    /// M5.5: a discovery helped by an artifact; subject = the discoverer; cause = the artifact's `ItemKind::code`;
    /// value = the knowledge node id.
    Eureka = 44,
    /// Automatic ordinary order; cause is its data rule id, value its sequence.
    StewardAction = 45,
    /// Automatic defence batch; cause is rule id, value is actual recruited count.
    StewardDefence = 46,
    /// Colony mind entered the critical band; subject is the person, cause the node slot, value its score.
    /// The cause side table retains the actual underlying chronicle origin when available.
    MindChoice = 47,
    /// First actual cooked item eaten; subject = eater, cause = item code, value = food units.
    FirstCookedMeal = 48,
    /// First preserved item actually stored; cause = item code, value = stored pieces.
    FirstDriedStore = 49,
    /// Winter preparation observation; value = stored units, cause = required units.
    WinterFoodPlan = 50,
    /// A winter ended with qualifying start stores; cause = winter year, value = remaining units.
    WinterStoredSurvived = 51,
    /// Hunger death's food evidence; subject = person, cause = shortage reason, value = stores.
    HungerFoodChain = 52,
    /// Actual food operation; immutable typed evidence lives in the food sidecar.
    FoodOperation = 53,
    /// First committed sowing; subject = farmer, value = crop code.
    FirstField = 54,
    /// First committed crop harvest; subject = farmer, value = crop code.
    FirstHarvest = 55,
    /// Established crop lost; cause 0 = winter frost, value = crop code.
    CropFailure = 56,
    /// First physically committed woven cloth; value = item code.
    FirstCloth = 57,
    /// First physically committed woven tunic; value = item code.
    FirstTunic = 58,
    /// M-SPINE: value = authored era order (resolves to era id); cause = state 0/1/2.
    EraChanged = 59,
    /// M-SPINE: value = immutable completed template catalogue ordinal.
    BuildingComplete = 60,
    /// A wild kid was physically captured into a completed pen.
    LivestockCaptured = 61,
    /// An actual same-species adult pair produced a kid.
    LivestockBorn = 62,
    /// Milk was physically placed after successful work.
    LivestockMilk = 63,
    /// An explicit order produced meat and hide.
    LivestockSlaughtered = 64,
    /// A livestock animal died of its recorded biological cause.
    LivestockDied = 65,
    /// A practitioner found a physical surface mineral deposit.
    OreDiscovered = 66,
    /// C2-b: an `ingot`-tagged item was made for the first time. subject = crafter;
    /// other = the miner with most recorded units of its inputs, if any; cause =
    /// `RecipeKind::code`; value = the ingot's `ItemKind::code`; typed facts in
    /// `MetalState::witnesses`; caused by its first imported input's `Traded` entry.
    FirstIngot = 67,
    /// C2-b: a worker swapped a held axe for a better stockpiled one. subject;
    /// cause = new `ItemKind::code`; value = old `ItemKind::code`.
    ToolUpgraded = 68,
    /// C2-b: first successful chop with a `tool`-tagged item kind. subject; cause =
    /// `ItemKind::code`; caused by the first-ingot entry of its cast metal, if any.
    FirstToolUsed = 69,
    /// M-GROW 3.1: steward laid out a new zone; cause = zone id;
    /// value = `people << 32 | slots`; settlement.
    ZoneLaidOut = 70,
    /// Occupied dwelling reached an authored stage; cause = site id, value = stage code.
    HouseStage = 71,
    /// Steward began an era-material upgrade; cause = site id, value = era order.
    MaterialWave = 72,
    /// M-GROW 3.6: the settlement reputation moved; value = reputation (0..=100); cause = the two largest
    /// causes, each a byte `(cause index + 1) << 1 | negative` (low byte first, 0 = none).
    ReputationChanged = 73,
    /// HOUSE1: a household formed (a neolocal pairing or a newcomer without a family household).
    /// subject = head; cause = household id; value = parent household id or -1; settlement.
    HouseholdFormed = 74,
    /// HOUSE1: a house changed owner. cause = house (root site) id; value =
    /// `household::pack_ownership_change(from, to, reason)`; settlement.
    HouseOwnershipChanged = 75,
    /// CONTENT1: the lean season is short and no food that keeps grows within reach; cause = year,
    /// value = missing lean-season units; caused by that day's `WinterFoodPlan`.
    LeanNoKeepingFood = 76,
    /// CONTENT1 (D-CONTENT1-10): a parked craft was taken up again. subject = who; other = its
    /// crafter when someone else took it; cause = recipe code; value = handover (0 own work,
    /// 1 crafter dead or gone, 2 reserve time over, 3 ordered) | (CancelReason of the
    /// interruption) << 8.
    CraftResumed = 77,
    /// CONTENT1 (D-CONTENT1-10): a know-how craft failed. subject = crafter; cause = recipe
    /// code; value = the crafter's skill level.
    CraftFailed = 78,
    /// M2-MIN: subject publicly refused a player assignment; value = will in
    /// milli-points, cause = number of nearby mood-bearing witnesses affected.
    OrderRefused = 79,
}

impl ChronicleKind {
    /// Every kind in discriminant order.
    pub const ALL: [ChronicleKind; 80] = [
        Self::Born,
        Self::FoundingMember,
        Self::Paired,
        Self::CameOfAge,
        Self::BecameElder,
        Self::Departed,
        Self::DepartureCancelled,
        Self::Settled,
        Self::Joined,
        Self::LeftSettlement,
        Self::Widowed,
        Self::Died,
        Self::SettlementFormed,
        Self::FissionStarted,
        Self::DaughterFounded,
        Self::FissionCancelled,
        Self::SettlementDissolved,
        Self::PorterDeparted,
        Self::PorterDelivered,
        Self::Quarrel,
        Self::VillagesEstranged,
        Self::VillagesReconciled,
        Self::HutBuilt,
        Self::RoomFormed,
        Self::ToolBroke,
        Self::KnowledgeLearned,
        Self::KnowledgeDiscovered,
        Self::KnowledgeAtRisk,
        Self::KnowledgeLost,
        Self::PressureBegan,
        Self::PressureEnded,
        Self::Hunted,
        Self::Fight,
        Self::Breakdown,
        Self::Drafted,
        Self::WolfKilled,
        Self::Sick,
        Self::Recovered,
        Self::MigrantsArrived,
        Self::MigrantsJoined,
        Self::MigrantsDeclined,
        Self::TraderArrived,
        Self::Traded,
        Self::TraderLeft,
        Self::Eureka,
        Self::StewardAction,
        Self::StewardDefence,
        Self::MindChoice,
        Self::FirstCookedMeal,
        Self::FirstDriedStore,
        Self::WinterFoodPlan,
        Self::WinterStoredSurvived,
        Self::HungerFoodChain,
        Self::FoodOperation,
        Self::FirstField,
        Self::FirstHarvest,
        Self::CropFailure,
        Self::FirstCloth,
        Self::FirstTunic,
        Self::EraChanged,
        Self::BuildingComplete,
        Self::LivestockCaptured,
        Self::LivestockBorn,
        Self::LivestockMilk,
        Self::LivestockSlaughtered,
        Self::LivestockDied,
        Self::OreDiscovered,
        Self::FirstIngot,
        Self::ToolUpgraded,
        Self::FirstToolUsed,
        Self::ZoneLaidOut,
        Self::HouseStage,
        Self::MaterialWave,
        Self::ReputationChanged,
        Self::HouseholdFormed,
        Self::HouseOwnershipChanged,
        Self::LeanNoKeepingFood,
        Self::CraftResumed,
        Self::CraftFailed,
        Self::OrderRefused,
    ];

    /// Stable numeric discriminant.
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Stable snake_case name (probe output).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Born => "born",
            Self::FoundingMember => "founding_member",
            Self::Paired => "paired",
            Self::CameOfAge => "came_of_age",
            Self::BecameElder => "became_elder",
            Self::Departed => "departed",
            Self::DepartureCancelled => "departure_cancelled",
            Self::Settled => "settled",
            Self::Joined => "joined",
            Self::LeftSettlement => "left_settlement",
            Self::Widowed => "widowed",
            Self::Died => "died",
            Self::SettlementFormed => "settlement_formed",
            Self::FissionStarted => "fission_started",
            Self::DaughterFounded => "daughter_founded",
            Self::FissionCancelled => "fission_cancelled",
            Self::SettlementDissolved => "settlement_dissolved",
            Self::PorterDeparted => "porter_departed",
            Self::PorterDelivered => "porter_delivered",
            Self::Quarrel => "quarrel",
            Self::VillagesEstranged => "villages_estranged",
            Self::VillagesReconciled => "villages_reconciled",
            Self::HutBuilt => "hut_built",
            Self::RoomFormed => "room_formed",
            Self::ToolBroke => "tool_broke",
            Self::KnowledgeLearned => "knowledge_learned",
            Self::KnowledgeDiscovered => "knowledge_discovered",
            Self::KnowledgeAtRisk => "knowledge_at_risk",
            Self::KnowledgeLost => "knowledge_lost",
            Self::PressureBegan => "pressure_began",
            Self::PressureEnded => "pressure_ended",
            Self::Hunted => "hunted",
            Self::Fight => "fight",
            Self::Breakdown => "breakdown",
            Self::Drafted => "drafted",
            Self::WolfKilled => "wolf_killed",
            Self::Sick => "sick",
            Self::Recovered => "recovered",
            Self::MigrantsArrived => "migrants_arrived",
            Self::MigrantsJoined => "migrants_joined",
            Self::MigrantsDeclined => "migrants_declined",
            Self::TraderArrived => "trader_arrived",
            Self::Traded => "traded",
            Self::TraderLeft => "trader_left",
            Self::Eureka => "eureka",
            Self::StewardAction => "steward_action",
            Self::StewardDefence => "steward_defence",
            Self::MindChoice => "mind_choice",
            Self::FirstCookedMeal => "first_cooked_meal",
            Self::FirstDriedStore => "first_dried_store",
            Self::WinterFoodPlan => "winter_food_plan",
            Self::WinterStoredSurvived => "winter_stored_survived",
            Self::HungerFoodChain => "hunger_food_chain",
            Self::FoodOperation => "food_operation",
            Self::FirstField => "first_field",
            Self::FirstHarvest => "first_harvest",
            Self::CropFailure => "crop_failure",
            Self::FirstCloth => "first_cloth",
            Self::FirstTunic => "first_tunic",
            Self::EraChanged => "era_changed",
            Self::BuildingComplete => "building_complete",
            Self::LivestockCaptured => "livestock_captured",
            Self::LivestockBorn => "livestock_born",
            Self::LivestockMilk => "livestock_milk",
            Self::LivestockSlaughtered => "livestock_slaughtered",
            Self::LivestockDied => "livestock_died",
            Self::OreDiscovered => "ore_discovered",
            Self::FirstIngot => "first_ingot",
            Self::ToolUpgraded => "tool_upgraded",
            Self::FirstToolUsed => "first_tool_used",
            Self::ZoneLaidOut => "zone_laid_out",
            Self::HouseStage => "house_stage",
            Self::MaterialWave => "material_wave",
            Self::ReputationChanged => "reputation_changed",
            Self::HouseholdFormed => "household_formed",
            Self::HouseOwnershipChanged => "house_ownership_changed",
            Self::LeanNoKeepingFood => "lean_no_keeping_food",
            Self::CraftResumed => "craft_resumed",
            Self::CraftFailed => "craft_failed",
            Self::OrderRefused => "order_refused",
        }
    }
}

/// Why a member left with a fission group (the phase of
/// `households::select_departure_explained` that first chose them).
#[repr(u8)]
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum DepartCause {
    /// Chosen by rank without a family rule (no households).
    Ranked = 0,
    /// The ranked adult whose household the seed phase took.
    Seed = 1,
    /// Another ranked member of a household taken by the seed or the fill.
    Household = 2,
    /// An unranked member of such a household: the kept elder partner
    /// (`game_v23`+).
    ElderPartner = 3,
    /// A single ranked person added by the `group_min` top-up.
    TopUp = 4,
}

impl DepartCause {
    /// Every cause in discriminant order.
    pub const ALL: [DepartCause; 5] = [
        Self::Ranked,
        Self::Seed,
        Self::Household,
        Self::ElderPartner,
        Self::TopUp,
    ];

    /// Stable numeric discriminant.
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Stable snake_case name (probe output).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ranked => "ranked",
            Self::Seed => "seed",
            Self::Household => "household",
            Self::ElderPartner => "elder_partner",
            Self::TopUp => "top_up",
        }
    }
}

/// One chronicle record. Field meanings depend on [`ChronicleKind`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ChronicleEntry {
    /// Simulation tick of the event.
    pub tick: u64,
    /// What happened.
    pub kind: ChronicleKind,
    /// The person the entry is about, if any.
    pub subject: Option<AgentId>,
    /// A second person (mother, partner, leader, …).
    pub other: Option<AgentId>,
    /// A third person (father).
    pub third: Option<AgentId>,
    /// The settlement the entry is about, if any.
    pub settlement: Option<SettlementId>,
    /// A second settlement (the parent of a daughter).
    pub settlement2: Option<SettlementId>,
    /// Kind-specific reason code.
    pub cause: u32,
    /// Kind-specific value.
    pub value: i64,
}

impl ChronicleEntry {
    /// An entry of `kind` at `tick` with every optional field empty.
    pub const fn new(tick: u64, kind: ChronicleKind) -> Self {
        Self {
            tick,
            kind,
            subject: None,
            other: None,
            third: None,
            settlement: None,
            settlement2: None,
            cause: 0,
            value: 0,
        }
    }

    /// With `subject`.
    pub const fn subject(mut self, id: AgentId) -> Self {
        self.subject = Some(id);
        self
    }

    /// With `other` (`None` keeps it empty).
    pub const fn other(mut self, id: Option<AgentId>) -> Self {
        self.other = id;
        self
    }

    /// With `third` (`None` keeps it empty).
    pub const fn third(mut self, id: Option<AgentId>) -> Self {
        self.third = id;
        self
    }

    /// With `settlement` (`None` keeps it empty).
    pub const fn settlement(mut self, id: Option<SettlementId>) -> Self {
        self.settlement = id;
        self
    }

    /// With `settlement2` (`None` keeps it empty).
    pub const fn settlement2(mut self, id: Option<SettlementId>) -> Self {
        self.settlement2 = id;
        self
    }

    /// With `cause`.
    pub const fn cause(mut self, cause: u32) -> Self {
        self.cause = cause;
        self
    }

    /// With `value`.
    pub const fn value(mut self, value: i64) -> Self {
        self.value = value;
        self
    }

    /// The distinct people named by the entry, in field order.
    pub fn agents(&self) -> impl Iterator<Item = AgentId> + '_ {
        let subject = self.subject;
        let other = self.other.filter(|id| Some(*id) != subject);
        let third = self
            .third
            .filter(|id| Some(*id) != subject && Some(*id) != other);
        [subject, other, third].into_iter().flatten()
    }

    /// The distinct settlements named by the entry, in field order.
    pub fn settlements(&self) -> impl Iterator<Item = SettlementId> + '_ {
        let first = self.settlement;
        let second = self.settlement2.filter(|id| Some(*id) != first);
        [first, second].into_iter().flatten()
    }
}

/// What is known of a person, kept after death.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PersonRecord {
    /// `Sex::female` when the person carried `Sex`.
    pub female: Option<bool>,
    /// `Life::born_tick` (founders before zero) when the person carried `Life`.
    pub born_tick: Option<i64>,
    /// `Kin::mother` when the person carried `Kin`.
    pub mother: Option<AgentId>,
    /// `Kin::father` when the person carried `Kin`.
    pub father: Option<AgentId>,
    /// Temperament as `[ns, ha, rd, p]` when the person carried one.
    pub temperament: Option<[u16; 4]>,
    /// Simulation tick of death.
    pub died_tick: Option<u64>,
    /// `DeathReason::as_u8` of the death.
    pub death_reason: Option<u8>,
}

/// M5 (ADR 0030): why an entry happened — the target of its "→ 왜?" line.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum CauseRef {
    /// Another chronicle entry (its index).
    Entry(u32),
    /// A pressure (its `PressureKind::code`), with the index of its
    /// `PressureBegan` entry when known.
    Pressure {
        /// The pressure kind code.
        kind: u32,
        /// Its `PressureBegan` entry.
        entry: Option<u32>,
    },
    /// A mood modifier (its code), with the entry that started it when there
    /// is one (the death a grief is for, the pressure a cold night came from).
    Modifier {
        /// The modifier code (`sim_core::colony::people::Modifier::code`).
        code: u8,
        /// The entry behind it.
        entry: Option<u32>,
    },
    /// M5.5 (ADR 0030 amendment): a mood modifier backed by a need-state sample taken when the entry happened
    /// (`Chronicle::sample`): hunger, thirst and last night's facts of the person, so the cause can be checked.
    Sample {
        /// The modifier code (`sim_core::colony::people::Modifier::code`).
        code: u8,
        /// The sample's index (`Chronicle::sample`).
        sample: u32,
    },
    /// Immutable building generation and command origin behind its completion.
    Building {
        /// Persistent template site identity.
        site: u32,
        /// Command-log record that created this completed generation.
        record: u32,
        /// Original player, housing-zone or steward request identity.
        origin: crate::colony::BuildCause,
    },
    /// Immutable livestock evidence, in the livestock witness namespace.
    Livestock {
        /// Exact chronicle append index whose typed facts are retained in the sidecar.
        witness: u32,
    },
    /// Immutable surface ore discovery evidence.
    Ore {
        /// Original Chronicle append index in the ore witness table.
        witness: u32,
    },
}

/// M5.5 (ADR 0030 amendment): a person's need state at one tick, the record behind a `CauseRef::Sample`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NeedSample {
    /// The person.
    pub agent: AgentId,
    /// The tick it was taken.
    pub tick: u64,
    /// Hunger in tenths of a point (0–1,000).
    pub hunger: u16,
    /// Thirst in tenths of a point (0–1,000).
    pub thirst: u16,
    /// Last night's facts (`Mood::nights`, bit 0 slept roofed, 1 slept outside, 2 cold).
    pub nights: u8,
    /// The entry behind the need when there is one (the cold snap or drought in force), for the "why?" chain.
    pub entry: Option<u32>,
}

/// The chronicle store (`SimResources::chronicle`).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Chronicle {
    entries: Vec<ChronicleEntry>,
    by_agent: BTreeMap<AgentId, Vec<u32>>,
    by_settlement: BTreeMap<SettlementId, Vec<u32>>,
    people: BTreeMap<AgentId, PersonRecord>,
    /// M5: the cause of an entry, by entry index (a side table: entries keep
    /// their V7 layout, so the baseline's chronicle files are unchanged).
    #[serde(default)]
    causes: BTreeMap<u32, CauseRef>,
    /// M5.5: need-state samples behind `CauseRef::Sample` causes, in append order (empty in the baseline).
    #[serde(default)]
    samples: Vec<NeedSample>,
}

impl Chronicle {
    /// An empty chronicle.
    pub fn new() -> Self {
        Self::default()
    }

    /// Append `entry` and index it under every named person and settlement
    /// (once per distinct id).
    pub fn push(&mut self, entry: ChronicleEntry) {
        let index = u32::try_from(self.entries.len()).unwrap_or(u32::MAX);
        for id in entry.agents() {
            self.by_agent.entry(id).or_default().push(index);
        }
        for id in entry.settlements() {
            self.by_settlement.entry(id).or_default().push(index);
        }
        self.entries.push(entry);
    }

    /// M5: append `entry` with its cause (if any) and return its index.
    pub fn push_caused(&mut self, entry: ChronicleEntry, cause: Option<CauseRef>) -> u32 {
        let index = u32::try_from(self.entries.len()).unwrap_or(u32::MAX);
        self.push(entry);
        if let Some(cause) = cause {
            self.causes.insert(index, cause);
        }
        index
    }

    /// CONTENT1: record a cause for an entry appended before its cause was known (a steward decline,
    /// whose `StewardAction` is logged after the command ran). Never overwrites a recorded cause.
    pub fn set_cause_once(&mut self, index: u32, cause: CauseRef) {
        if (index as usize) < self.entries.len() {
            self.causes.entry(index).or_insert(cause);
        }
    }

    /// CONTENT1: the index of the latest entry matching `f` (a cause lookup for rare events).
    pub fn last_index_where(&self, f: impl Fn(&ChronicleEntry) -> bool) -> Option<u32> {
        self.entries
            .iter()
            .rposition(f)
            .and_then(|i| u32::try_from(i).ok())
    }

    /// M5: the cause recorded for entry `index`.
    pub fn cause_of(&self, index: u32) -> Option<CauseRef> {
        self.causes.get(&index).copied()
    }

    /// M5: the entry at `index`.
    pub fn entry(&self, index: u32) -> Option<&ChronicleEntry> {
        self.entries.get(index as usize)
    }

    /// M5: indices of the entries naming person `id`, in append order.
    pub fn indices_of_agent(&self, id: AgentId) -> &[u32] {
        self.by_agent.get(&id).map_or(&[], |v| v.as_slice())
    }

    /// The indices of the entries naming settlement `id`, in append order.
    pub fn indices_of_settlement(&self, id: SettlementId) -> &[u32] {
        self.by_settlement.get(&id).map_or(&[], |v| v.as_slice())
    }

    /// M5.5: keep a need-state sample and return its index (for `CauseRef::Sample`).
    pub fn push_sample(&mut self, sample: NeedSample) -> u32 {
        let index = u32::try_from(self.samples.len()).unwrap_or(u32::MAX);
        self.samples.push(sample);
        index
    }

    /// M5.5: the need-state sample `index`.
    pub fn sample(&self, index: u32) -> Option<&NeedSample> {
        self.samples.get(index as usize)
    }

    /// M5: every recorded cause, by entry index.
    pub fn causes(&self) -> impl Iterator<Item = (u32, CauseRef)> + '_ {
        self.causes.iter().map(|(i, c)| (*i, *c))
    }

    /// Create the record of `id` the first time it is seen: `record` is called
    /// only when the table has no record yet, and `None` (e.g. the person is
    /// not alive) leaves the table unchanged.
    pub fn ensure_person(&mut self, id: AgentId, record: impl FnOnce() -> Option<PersonRecord>) {
        if let std::collections::btree_map::Entry::Vacant(slot) = self.people.entry(id) {
            if let Some(person) = record() {
                slot.insert(person);
            }
        }
    }

    /// Record a death: fill `died_tick` / `death_reason`, creating the record
    /// from `record` (the components read before despawn) if it is missing.
    pub fn close_person(
        &mut self,
        id: AgentId,
        tick: u64,
        reason: u8,
        record: impl FnOnce() -> PersonRecord,
    ) {
        let person = self.people.entry(id).or_insert_with(record);
        person.died_tick = Some(tick);
        person.death_reason = Some(reason);
    }

    /// Whether `id` already has a `FoundingMember` entry (shapes the
    /// formation entry only; never read by simulation logic).
    pub fn has_founding_member(&self, id: AgentId) -> bool {
        self.of_agent(id)
            .any(|entry| entry.kind == ChronicleKind::FoundingMember && entry.subject == Some(id))
    }

    /// Every entry in append order.
    pub fn entries(&self) -> &[ChronicleEntry] {
        &self.entries
    }

    /// Entries naming person `id`, in append order.
    pub fn of_agent(&self, id: AgentId) -> impl Iterator<Item = &ChronicleEntry> + '_ {
        self.by_agent
            .get(&id)
            .into_iter()
            .flatten()
            .filter_map(|&index| self.entries.get(index as usize))
    }

    /// Entries naming settlement `id`, in append order.
    pub fn of_settlement(&self, id: SettlementId) -> impl Iterator<Item = &ChronicleEntry> + '_ {
        self.by_settlement
            .get(&id)
            .into_iter()
            .flatten()
            .filter_map(|&index| self.entries.get(index as usize))
    }

    /// The record of person `id`, alive or dead.
    pub fn person(&self, id: AgentId) -> Option<&PersonRecord> {
        self.people.get(&id)
    }

    /// Every person record in AgentId order.
    pub fn people(&self) -> impl Iterator<Item = (AgentId, &PersonRecord)> + '_ {
        self.people.iter().map(|(id, person)| (*id, person))
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether no entry was recorded.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Number of person records.
    pub fn person_count(&self) -> usize {
        self.people.len()
    }

    /// Size estimate in bytes (Pass 19 C5): entries times
    /// `size_of::<ChronicleEntry>()`, plus the two indexes (keys, `Vec`
    /// headers and `u32` positions), plus the person table (keys and
    /// records). Allocator slack and B-tree node overhead are not counted.
    pub fn approx_bytes(&self) -> usize {
        use std::mem::size_of;
        let vec_header = size_of::<Vec<u32>>();
        let agent_index: usize = self
            .by_agent
            .values()
            .map(|refs| size_of::<AgentId>() + vec_header + refs.len() * size_of::<u32>())
            .sum();
        let settlement_index: usize = self
            .by_settlement
            .values()
            .map(|refs| size_of::<SettlementId>() + vec_header + refs.len() * size_of::<u32>())
            .sum();
        self.entries.len() * size_of::<ChronicleEntry>()
            + agent_index
            + settlement_index
            + self.people.len() * (size_of::<AgentId>() + size_of::<PersonRecord>())
            + self.causes.len() * (size_of::<u32>() + size_of::<CauseRef>())
            + self.samples.len() * size_of::<NeedSample>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(female: bool) -> PersonRecord {
        PersonRecord {
            female: Some(female),
            born_tick: Some(-100),
            temperament: Some([1, 2, 3, 4]),
            ..PersonRecord::default()
        }
    }

    #[test]
    fn discriminants_are_stable() {
        for (index, kind) in ChronicleKind::ALL.iter().enumerate() {
            assert_eq!(usize::from(kind.as_u8()), index);
        }
        for (index, cause) in DepartCause::ALL.iter().enumerate() {
            assert_eq!(usize::from(cause.as_u8()), index);
        }
        assert_eq!(ChronicleKind::SettlementDissolved.as_u8(), 16);
        // Pass 20: kinds 17–21 appended; 0–16 unchanged.
        assert_eq!(ChronicleKind::PorterDeparted.as_u8(), 17);
        assert_eq!(ChronicleKind::PorterDelivered.as_u8(), 18);
        assert_eq!(ChronicleKind::Quarrel.as_u8(), 19);
        assert_eq!(ChronicleKind::VillagesEstranged.as_u8(), 20);
        assert_eq!(ChronicleKind::VillagesReconciled.as_u8(), 21);
        // M1: kind 22 appended; 0–21 unchanged.
        assert_eq!(ChronicleKind::HutBuilt.as_u8(), 22);
        // M3: kind 23 appended; 0–22 unchanged.
        assert_eq!(ChronicleKind::RoomFormed.as_u8(), 23);
        // M4: kind 24 appended; 0–23 unchanged.
        assert_eq!(ChronicleKind::ToolBroke.as_u8(), 24);
        assert_eq!(ChronicleKind::KnowledgeLost.as_u8(), 28);
        // M5: kinds 29–37 appended; 0–28 unchanged.
        assert_eq!(ChronicleKind::PressureBegan.as_u8(), 29);
        assert_eq!(ChronicleKind::Recovered.as_u8(), 37);
        assert_eq!(ChronicleKind::MigrantsArrived.as_u8(), 38);
        assert_eq!(ChronicleKind::Eureka.as_u8(), 44);
        // M5.5: kinds 38–44 appended; 0–37 unchanged.
        // M-UX: kind 45 appended; 0–44 unchanged.
        assert_eq!(ChronicleKind::StewardAction.as_u8(), 45);
        assert_eq!(ChronicleKind::StewardAction.as_str(), "steward_action");
        assert_eq!(ChronicleKind::StewardDefence.as_u8(), 46);
        assert_eq!(ChronicleKind::MindChoice.as_u8(), 47);
        assert_eq!(ChronicleKind::MindChoice.as_str(), "mind_choice");
        assert_eq!(ChronicleKind::FoodOperation.as_u8(), 53);
        assert_eq!(ChronicleKind::FoodOperation.as_str(), "food_operation");
        assert_eq!(ChronicleKind::FirstField.as_u8(), 54);
        assert_eq!(ChronicleKind::FirstHarvest.as_u8(), 55);
        assert_eq!(ChronicleKind::CropFailure.as_u8(), 56);
        assert_eq!(ChronicleKind::FirstCloth.as_u8(), 57);
        assert_eq!(ChronicleKind::FirstTunic.as_u8(), 58);
        assert_eq!(ChronicleKind::EraChanged.as_u8(), 59);
        assert_eq!(ChronicleKind::BuildingComplete.as_u8(), 60);
        assert_eq!(
            ChronicleKind::BuildingComplete.as_str(),
            "building_complete"
        );
        assert_eq!(ChronicleKind::LivestockCaptured.as_u8(), 61);
        assert_eq!(ChronicleKind::LivestockBorn.as_u8(), 62);
        assert_eq!(ChronicleKind::LivestockMilk.as_u8(), 63);
        assert_eq!(ChronicleKind::LivestockSlaughtered.as_u8(), 64);
        assert_eq!(ChronicleKind::LivestockDied.as_u8(), 65);
        assert_eq!(ChronicleKind::OreDiscovered.as_u8(), 66);
        assert_eq!(ChronicleKind::OreDiscovered.as_str(), "ore_discovered");
        assert_eq!(ChronicleKind::FirstIngot.as_u8(), 67);
        assert_eq!(ChronicleKind::ToolUpgraded.as_u8(), 68);
        assert_eq!(ChronicleKind::FirstToolUsed.as_u8(), 69);
        // M-GROW 3.1: kind 70 appended; 0–69 unchanged.
        assert_eq!(ChronicleKind::ZoneLaidOut.as_u8(), 70);
        assert_eq!(ChronicleKind::ZoneLaidOut.as_str(), "zone_laid_out");
        // M-GROW 3.6: kind 73 appended.
        assert_eq!(ChronicleKind::ReputationChanged.as_u8(), 73);
        // HOUSE1: kinds 74–75 appended.
        assert_eq!(ChronicleKind::HouseholdFormed.as_u8(), 74);
        assert_eq!(ChronicleKind::HouseOwnershipChanged.as_u8(), 75);
        assert_eq!(ChronicleKind::OrderRefused.as_u8(), 79);
        assert_eq!(ChronicleKind::OrderRefused.as_str(), "order_refused");
        assert_eq!(ChronicleKind::ALL.len(), 80);
        let names: std::collections::BTreeSet<&str> =
            ChronicleKind::ALL.iter().map(|k| k.as_str()).collect();
        assert_eq!(names.len(), 80);
        assert_eq!(DepartCause::TopUp.as_u8(), 4);
    }

    #[test]
    fn push_indexes_every_distinct_agent_and_settlement_once() {
        let mut chronicle = Chronicle::new();
        chronicle.push(
            ChronicleEntry::new(5, ChronicleKind::Born)
                .subject(10)
                .other(Some(3))
                .third(Some(4))
                .settlement(Some(1)),
        );
        chronicle.push(
            ChronicleEntry::new(6, ChronicleKind::Settled)
                .subject(3)
                .other(Some(3))
                .settlement(Some(2))
                .settlement2(Some(2)),
        );
        chronicle.push(
            ChronicleEntry::new(7, ChronicleKind::SettlementFormed)
                .settlement(Some(1))
                .value(9),
        );
        assert_eq!(chronicle.len(), 3);
        assert!(!chronicle.is_empty());
        let ticks =
            |entries: Vec<&ChronicleEntry>| entries.iter().map(|e| e.tick).collect::<Vec<_>>();
        assert_eq!(ticks(chronicle.of_agent(3).collect()), vec![5, 6]);
        assert_eq!(ticks(chronicle.of_agent(4).collect()), vec![5]);
        assert_eq!(ticks(chronicle.of_agent(10).collect()), vec![5]);
        assert_eq!(ticks(chronicle.of_agent(99).collect()), Vec::<u64>::new());
        assert_eq!(ticks(chronicle.of_settlement(1).collect()), vec![5, 7]);
        assert_eq!(ticks(chronicle.of_settlement(2).collect()), vec![6]);
        assert_eq!(chronicle.by_agent[&3], vec![0, 1]);
        assert_eq!(chronicle.by_settlement[&2], vec![1]);
    }

    #[test]
    fn entries_keep_append_order() {
        let mut chronicle = Chronicle::new();
        for tick in [9, 3, 7] {
            chronicle.push(ChronicleEntry::new(tick, ChronicleKind::CameOfAge).subject(1));
        }
        assert_eq!(
            chronicle
                .entries()
                .iter()
                .map(|e| e.tick)
                .collect::<Vec<_>>(),
            vec![9, 3, 7]
        );
    }

    #[test]
    fn person_table_is_created_once_and_outlives_death() {
        let mut chronicle = Chronicle::new();
        chronicle.ensure_person(1, || Some(person(true)));
        // A second ensure never calls the closure or overwrites.
        chronicle.ensure_person(1, || panic!("record must not be rebuilt"));
        chronicle.ensure_person(2, || None);
        assert!(chronicle.person(2).is_none());
        chronicle.close_person(1, 50, 3, || panic!("record exists"));
        let one = chronicle.person(1).expect("record");
        assert_eq!(
            (one.female, one.died_tick, one.death_reason),
            (Some(true), Some(50), Some(3))
        );
        // A death without a prior record creates it from the components.
        chronicle.close_person(7, 60, 0, || person(false));
        let seven = chronicle.person(7).expect("created at death");
        assert_eq!(
            (seven.female, seven.born_tick, seven.died_tick),
            (Some(false), Some(-100), Some(60))
        );
        assert_eq!(
            chronicle.people().map(|(id, _)| id).collect::<Vec<_>>(),
            vec![1, 7]
        );
        assert_eq!(chronicle.person_count(), 2);
    }

    #[test]
    fn founding_member_lookup_reads_only_that_kind() {
        let mut chronicle = Chronicle::new();
        chronicle.push(
            ChronicleEntry::new(1, ChronicleKind::Joined)
                .subject(4)
                .settlement(Some(1)),
        );
        assert!(!chronicle.has_founding_member(4));
        chronicle.push(
            ChronicleEntry::new(2, ChronicleKind::FoundingMember)
                .subject(4)
                .settlement(Some(1)),
        );
        assert!(chronicle.has_founding_member(4));
        assert!(!chronicle.has_founding_member(5));
    }

    #[test]
    fn approx_bytes_counts_entries_indexes_and_people() {
        let mut chronicle = Chronicle::new();
        assert_eq!(chronicle.approx_bytes(), 0);
        chronicle.push(ChronicleEntry::new(1, ChronicleKind::CameOfAge).subject(4));
        chronicle.ensure_person(4, || Some(PersonRecord::default()));
        let expected = std::mem::size_of::<ChronicleEntry>()
            + std::mem::size_of::<AgentId>()
            + std::mem::size_of::<Vec<u32>>()
            + 4
            + std::mem::size_of::<AgentId>()
            + std::mem::size_of::<PersonRecord>();
        assert_eq!(chronicle.approx_bytes(), expected);
    }
}
