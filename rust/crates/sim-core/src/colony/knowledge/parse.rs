//! Raw knowledge validation and local catalog reference resolution; no bootstrap calls.
use super::*;
use crate::colony::content::Catalog;
use crate::colony::{Designation, SkillKind};
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct FileRaw {
    schema_version: u32,
    absent_markers: Vec<(String, u16)>,
    /// CONTENT1 (D-CONTENT1-21): per practice event, one in `n` by difficulty 1..=3.
    #[serde(default = "default_practice_odds")]
    practice_event_odds: Vec<u32>,
    knowledge: Vec<NodeRaw>,
}

/// CONTENT1 (D-CONTENT1-21): the default distinct practice days of MadeWithin / PracticedWithin
/// (D-CONTENT1-20 had 2; reverted to 1).
fn one_day() -> u8 {
    1
}

/// CONTENT1 (D-CONTENT1-21): practice-event discovery odds when knowledge.ron names none.
fn default_practice_odds() -> Vec<u32> {
    vec![4, 6, 8]
}

#[derive(Deserialize, Serialize)]
enum CondRaw {
    Stockpile(String, u16),
    Skill(String, u8),
    Knows(String, u16),
    ClayBankNear(u32),
    Practice {
        job_kind: String,
        count: u32,
    },
    Trades(u32),
    Made(String, u16),
    MadeWithin {
        item: String,
        n: u16,
        days: u16,
        #[serde(default = "one_day")]
        min_days: u8,
    },
    PracticedWithin {
        item: String,
        n: u16,
        days: u16,
        #[serde(default = "one_day")]
        min_days: u8,
    },
    OreSeen(u16),
    Endured(String, u16),
}

#[derive(Deserialize, Serialize)]
enum GateRaw {
    Recipe(String),
    Blueprint(String),
    Workshop(String),
    Designation(String),
    Channel(String),
    Lore(String),
}

#[derive(Deserialize, Serialize)]
enum SeedRaw {
    None,
    All,
    Count(u8),
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct NodeRaw {
    id: String,
    lane: String,
    era: String,
    #[serde(default = "default_tier")]
    tier: u8,
    #[serde(default)]
    status: ContentStatus,
    #[serde(default)]
    debt: Option<String>,
    #[serde(default)]
    retention: Retention,
    threshold: u16,
    prereqs: Vec<String>,
    difficulty: u8,
    discover: Vec<CondRaw>,
    gates: Vec<GateRaw>,
    marker_weight: u16,
    seed: SeedRaw,
    name_key: String,
}

fn default_tier() -> u8 {
    1
}

fn designation_from_name(name: &str) -> Option<Designation> {
    match name {
        "chop" => Some(Designation::Chop),
        "quarry" => Some(Designation::Quarry),
        "dig" => Some(Designation::Dig),
        "deconstruct" => Some(Designation::Deconstruct),
        "clay_pit" => Some(Designation::ClayPit),
        "hunt" => Some(Designation::Hunt),
        "harvest" => Some(Designation::Harvest),
        "mine" => Some(Designation::Mine),
        _ => None,
    }
}

fn raw_file(text: &str) -> Result<FileRaw, String> {
    let file: FileRaw = ron::from_str(text).map_err(|e| format!("knowledge.ron: {e}"))?;
    if file.schema_version != 1 || file.knowledge.len() > MAX_NODES {
        return Err("knowledge.ron: expected schema 1 and at most 256 nodes".into());
    }
    Ok(file)
}

/// Append extension records without replacing or reordering the base prefix.
pub(crate) fn merge_sources(base: &str, extension: &str) -> Result<String, String> {
    let mut base = raw_file(base)?;
    let extension = raw_file(extension)?;
    base.knowledge.extend(extension.knowledge);
    base.absent_markers.extend(extension.absent_markers);
    if base.knowledge.len() > MAX_NODES {
        return Err("knowledge.ron: appended map exceeds 256 nodes".into());
    }
    ron::to_string(&base).map_err(|e| format!("knowledge.ron merge: {e}"))
}

/// Resolve raw names exclusively against the supplied, locally built catalog.
pub(crate) fn parse_with_catalog(text: &str, catalog: &Catalog) -> Result<KnowledgeDefs, String> {
    let file = raw_file(text)?;
    if file.knowledge.is_empty() {
        return Err("knowledge.ron: the selected map must contain nodes".into());
    }
    let eras = crate::colony::eras::EraCatalog::parse(
        catalog.source_text("eras.ron").map_err(|e| e.to_string())?,
    )?;
    let names: Vec<&str> = file.knowledge.iter().map(|n| n.id.as_str()).collect();
    let id_of = |name: &str| -> Result<KnowledgeId, String> {
        names
            .iter()
            .position(|n| *n == name)
            .and_then(|i| u8::try_from(i).ok())
            .ok_or_else(|| format!("knowledge.ron: unknown knowledge {name}"))
    };
    let mut nodes = Vec::with_capacity(names.len());
    for (i, raw) in file.knowledge.iter().enumerate() {
        if raw.id.is_empty()
            || names[..i].contains(&raw.id.as_str())
            || raw.threshold == 0
            || raw.threshold > 1000
            || !(1..=3).contains(&raw.difficulty)
            || !(1..=4).contains(&raw.tier)
            || (matches!(raw.seed, SeedRaw::None) && raw.discover.is_empty())
            || (raw.status == ContentStatus::Inert && raw.debt.as_deref().is_none_or(str::is_empty))
        {
            return Err(format!(
                "knowledge.ron: invalid or duplicate node {}",
                raw.id
            ));
        }
        let discover = raw
            .discover
            .iter()
            .map(|c| {
                Ok(match c {
                    CondRaw::Stockpile(item, n) => Cond::Stockpile(
                        catalog
                            .item_by_name(item)
                            .ok_or_else(|| format!("unknown item {item}"))?,
                        *n,
                    ),
                    CondRaw::Skill(skill, level) => Cond::Skill(
                        SkillKind::from_name(skill)
                            .ok_or_else(|| format!("unknown skill {skill}"))?,
                        *level,
                    ),
                    CondRaw::Knows(node, p) => Cond::Knows(id_of(node)?, *p),
                    CondRaw::ClayBankNear(d) => Cond::ClayBankNear(*d),
                    CondRaw::Made(item, n) => {
                        if *n == 0 {
                            return Err("Made count must be positive".into());
                        }
                        Cond::Made(
                            catalog
                                .item_by_name(item)
                                .ok_or_else(|| format!("unknown item {item}"))?,
                            *n,
                        )
                    }
                    CondRaw::MadeWithin { item, n, days, min_days }
                    | CondRaw::PracticedWithin { item, n, days, min_days } => {
                        if *n == 0 || *days == 0 || *min_days == 0 || u16::from(*min_days) > *days {
                            return Err("MadeWithin/PracticedWithin: n, days, min_days must be positive and min_days <= days".into());
                        }
                        let kind = catalog
                            .item_by_name(item)
                            .ok_or_else(|| format!("unknown item {item}"))?;
                        if matches!(c, CondRaw::MadeWithin { .. }) {
                            Cond::MadeWithin(kind, *n, *days, *min_days)
                        } else {
                            Cond::PracticedWithin(kind, *n, *days, *min_days)
                        }
                    }
                    CondRaw::OreSeen(n) => {
                        if *n == 0 {
                            return Err("OreSeen count must be positive".into());
                        }
                        Cond::OreSeen(*n)
                    }
                    CondRaw::Endured(kind, n) => {
                        if *n == 0 {
                            return Err("Endured count must be positive".into());
                        }
                        Cond::Endured(
                            // The catalog being built (the installed one would re-enter its own init).
                            catalog
                                .pressure_by_name(kind)
                                .ok_or_else(|| format!("unknown pressure {kind}"))?,
                            *n,
                        )
                    }
                    CondRaw::Trades(count) => {
                        if *count == 0 {
                            return Err("Trades count must be positive".into());
                        }
                        Cond::Trades(*count)
                    }
                    CondRaw::Practice { job_kind, count } => {
                        if *count == 0 {
                            return Err("Practice count must be positive".into());
                        }
                        Cond::Practice(
                            crate::colony::JobKind::code_for_name(job_kind)
                                .ok_or_else(|| format!("unknown practice job {job_kind}"))?,
                            *count,
                        )
                    }
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let gates = raw
            .gates
            .iter()
            .filter(|_| raw.status == ContentStatus::Connected)
            .map(|gate| {
                Ok(match gate {
                    GateRaw::Recipe(name) => Gate::Recipe(
                        catalog
                            .recipe_by_name(name)
                            .ok_or_else(|| format!("unknown recipe {name}"))?,
                    ),
                    GateRaw::Blueprint(name) => Gate::Blueprint(
                        catalog
                            .blueprint_by_name(name)
                            .ok_or_else(|| format!("unknown blueprint {name}"))?,
                    ),
                    GateRaw::Workshop(name) => {
                        let id = catalog
                            .blueprint_by_name(name)
                            .ok_or_else(|| format!("unknown workshop {name}"))?;
                        if !catalog.blueprint(id).is_some_and(|def| {
                            def.completion == crate::colony::content::CompletionCategory::Workshop
                        }) {
                            return Err(format!("blueprint {name} is not a workshop"));
                        }
                        Gate::Workshop(id)
                    }
                    GateRaw::Designation(name) => Gate::Designation(
                        designation_from_name(name)
                            .ok_or_else(|| format!("unknown designation {name}"))?,
                    ),
                    GateRaw::Channel(name) => Gate::Channel(match name.as_str() {
                        "apprenticeship" => Channel::Apprenticeship,
                        "oral" => Channel::Oral,
                        _ => return Err(format!("unknown channel {name}")),
                    }),
                    GateRaw::Lore(name) => Gate::Lore(match name.as_str() {
                        "hearth" => Lore::Hearth,
                        "forage" => Lore::Forage,
                        "water" => Lore::Water,
                        "barter" => Lore::Barter,
                        _ => return Err(format!("unknown lore {name}")),
                    }),
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        nodes.push(KnowledgeDef {
            retention: raw.retention,
            id: u8::try_from(i).map_err(|e| e.to_string())?,
            name: raw.id.clone(),
            lane: Lane(
                eras.lane_order(&raw.lane)
                    .ok_or_else(|| format!("unknown lane {}", raw.lane))?,
            ),
            era: Era(eras
                .eras
                .iter()
                .find(|era| era.id == raw.era)
                .map(|era| era.order)
                .ok_or_else(|| format!("unknown era {}", raw.era))?),
            tier: raw.tier,
            status: raw.status,
            debt: raw.debt.clone(),
            inert_gates: if raw.status == ContentStatus::Inert {
                raw.gates
                    .iter()
                    .map(|g| ron::to_string(g).map_err(|e| e.to_string()))
                    .collect::<Result<_, _>>()?
            } else {
                Vec::new()
            },
            threshold: raw.threshold,
            prereqs: raw
                .prereqs
                .iter()
                .map(|p| id_of(p))
                .collect::<Result<_, _>>()?,
            difficulty: raw.difficulty,
            discover,
            gates,
            marker_weight: raw.marker_weight,
            seed: match raw.seed {
                SeedRaw::None => Seeding::Nobody,
                SeedRaw::All => Seeding::All,
                SeedRaw::Count(n) => Seeding::Count(n),
            },
            name_key: raw.name_key.clone(),
        });
    }
    if file.practice_event_odds.len() != 3 || file.practice_event_odds.contains(&0) {
        return Err(
            "knowledge.ron: practice_event_odds needs three positive odds (difficulty 1..=3)"
                .into(),
        );
    }
    let defs = KnowledgeDefs {
        eras,
        nodes,
        absent_markers: file.absent_markers,
        practice_event_odds: [
            file.practice_event_odds[0],
            file.practice_event_odds[1],
            file.practice_event_odds[2],
        ],
    };
    validate_graph(&defs)?;
    Ok(defs)
}

fn validate_graph(defs: &KnowledgeDefs) -> Result<(), String> {
    let mut complete = KnowledgeMask::ZERO;
    while complete.count_ones() < u32::try_from(defs.nodes.len()).unwrap_or(u32::MAX) {
        let before = complete;
        for node in &defs.nodes {
            if node.prereqs.iter().all(|id| complete & bit(*id) != 0) {
                complete |= bit(node.id);
            }
        }
        if before == complete {
            return Err("knowledge.ron: cyclic prerequisites".into());
        }
    }
    Ok(())
}
