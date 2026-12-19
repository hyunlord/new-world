//! The colony probe (M1 goal 6.4, 10): `worldsim_probe --scene colony`.
//!
//! Runs `sim_test::colony_engine(seed)` for `--days`, applying a command
//! script (`--commands FILE`, JSON) at its ticks right before that tick's
//! systems, exactly as the bridge does between frames. It checks the 7.6
//! invariants every tick and measures the evaluation bars (U1–U6). Outputs in
//! `--out`: `summary.json` (no timings: byte-identical between a run and its
//! replay), `timing.json`, and with `--commands-out DIR` each seed's applied
//! command log as `colony_s<seed>_commands.json` (concrete commands, the same
//! JSON form, replayable with `--commands`). `--check-determinism` runs a twin
//! in lockstep and compares `colony_fingerprint` every 240 ticks.
//! M1.5 (measurement only; `summary.json` unchanged): `--chronicle-out DIR`
//! writes each seed's `chronicle_<seed>.json` (`chronicle_out::write`), and
//! `churn.json` holds the job-churn diagnosis per seed (`probe::churn`).
//! M3 (tooling): `--save-at TICK --save-out FILE` (one seed only) writes the
//! engine's save bytes (`sim_systems::save::save`) when the run reaches TICK;
//! the bridge's `load_world(path)` opens the file (`tools/v8/capture.gd --m3-set`).
//!
//! Script entries: `{"tick": T, "cmd": NAME, ...}` with the fields of the
//! command (`designate_chop`/`cancel_area`/`add_stockpile`/`remove_zone_area`:
//! `x0 y0 x1 y1`; `designate_chop_tiles`: `tiles` [[x, y], …];
//! `place_blueprint`: `kind`, `x`, `y`; `set_drafted`: `agent`, `drafted`), or
//! a `"resolve"` key that the probe resolves against the world at tick T
//! (goal 10.1; see [`resolve`]). M3 (goal 3.4): an entry with `"every_days": n`
//! is applied again every `n` days after it was first applied (resolved anew each time).
use serde_json::{json, Value};
use sim_core::colony::workshop::work_tile_of;
use sim_core::colony::{
    BillMode, BlueprintKind, Carry, Command, CommandRecord, ItemKind, Job, NodeKind, RecipeKind,
    WorkType,
};
use sim_core::components::{Agent, Child, Elder, Position};
use sim_engine::SimEngine;
use sim_systems::commands::{check_blueprint, submit};
use sim_systems::runtime::jobs::invariants;
use sim_systems::runtime::jobs::items::{chebyshev, under_building};
use sim_systems::worldgen::colony::hearth;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Instant;

/// Ticks per game day.
const DAY: u64 = sim_core::rules::COLONY_TICKS_PER_DAY; // v5 M1b: the colony day
/// Longest run (days): 20 colony years of 24 days.
pub const MAX_DAYS: u64 = 480;

type Tile = (u32, u32);
/// `(centre distance, y, x)`: the hut-spot ordering key.
type SpotKey = (u32, u32, u32);
/// One worker in the fingerprint: AgentId, job, load, tile.
type WorkerRow = (u64, Option<Job>, Option<Carry>, Tile);

/// Parsed colony probe arguments.
#[derive(Debug, Clone)]
pub struct ColonyArgs {
    /// Half-open seed range.
    pub seeds: std::ops::Range<u64>,
    /// Days to run.
    pub days: u64,
    /// Worker threads (1–8).
    pub workers: usize,
    /// Output directory.
    pub out: PathBuf,
    /// Command script (`None` = no orders).
    pub commands: Option<PathBuf>,
    /// Where to write each seed's applied command log.
    pub commands_out: Option<PathBuf>,
    /// Run a lockstep twin and compare fingerprints.
    pub check_determinism: bool,
    /// Where to write each seed's chronicle (`chronicle_<seed>.json`).
    pub chronicle_out: Option<PathBuf>,
    /// Save the world when the run reaches this tick (with `save_out`, one seed).
    pub save_at: Option<u64>,
    /// Where `save_at` writes the save bytes.
    pub save_out: Option<PathBuf>,
    /// M5: `--story on|off|no-beasts` — the storyteller on (the default), off (the
    /// no-pressure control), or without beasts (the soak: wolves off).
    pub story: String,
    /// M5.5: `--neighbours on|off` — the neighbours, migrants and caravans on (the default) or off (the control).
    pub neighbours: String,
    /// Explicit automatic assistant opt-in; probes default to off.
    pub steward: bool,
    /// Explicit defence arm; absent retains historical probe setup.
    pub defence: Option<bool>,
    /// Opt-in M-UX2 observer policy receipt digest, validated externally.
    pub mux2_policy: Option<String>,
    /// Opt-in read-only B4 observer with externally verified metadata digest.
    pub b4: Option<super::b4::Config>,
}

impl ColonyArgs {
    /// Parse argv (without the program name); `--scene colony` is accepted and ignored.
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut parsed = Self {
            seeds: 0..1,
            days: 10,
            workers: 4,
            out: PathBuf::from("colony_probe"),
            commands: None,
            commands_out: None,
            check_determinism: false,
            chronicle_out: None,
            save_at: None,
            save_out: None,
            story: "on".into(),
            neighbours: "on".into(),
            steward: false,
            defence: None,
            mux2_policy: None,
            b4: None,
        };
        let mut mux2_observe = false;
        let (mut observe, mut manifest, mut digest) = (false, None, None);
        let mut args = args.into_iter();
        while let Some(flag) = args.next() {
            if flag == "--mux2-observe" {
                if mux2_observe {
                    return Err("duplicate --mux2-observe".into());
                }
                mux2_observe = true;
                continue;
            }
            if flag == "--b4-observe" {
                if observe {
                    return Err("duplicate --b4-observe".into());
                }
                observe = true;
                continue;
            }
            if flag == "--check-determinism" {
                parsed.check_determinism = true;
                continue;
            }
            let value = args
                .next()
                .ok_or_else(|| format!("missing value for {flag}"))?;
            match flag.as_str() {
                "--defence" if matches!(value.as_str(), "on" | "off") => {
                    if parsed.defence.replace(value == "on").is_some() {
                        return Err("duplicate --defence".into());
                    }
                }
                "--mux2-policy-sha256" => {
                    if value.len() != 64
                        || !value
                            .bytes()
                            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                    {
                        return Err("invalid M-UX2 policy SHA256".into());
                    }
                    if parsed.mux2_policy.replace(value).is_some() {
                        return Err("duplicate M-UX2 policy digest".into());
                    }
                }
                "--b4-manifest" => {
                    if manifest.replace(PathBuf::from(value)).is_some() {
                        return Err("duplicate --b4-manifest".into());
                    }
                }
                "--b4-manifest-sha256" => {
                    if digest.replace(value).is_some() {
                        return Err("duplicate --b4-manifest-sha256".into());
                    }
                }
                "--scene" if value == "colony" => {}
                "--seeds" => {
                    let (a, b) = value
                        .split_once("..")
                        .ok_or("seeds must be a..b (half-open)")?;
                    parsed.seeds = a.parse().map_err(|_| "invalid seed start")?
                        ..b.parse().map_err(|_| "invalid seed end")?;
                }
                "--days" => parsed.days = value.parse().map_err(|_| "invalid days")?,
                "--workers" => parsed.workers = value.parse().map_err(|_| "invalid workers")?,
                "--out" => parsed.out = value.into(),
                "--commands" => parsed.commands = Some(value.into()),
                "--commands-out" => parsed.commands_out = Some(value.into()),
                "--chronicle-out" => parsed.chronicle_out = Some(value.into()),
                "--save-at" => {
                    parsed.save_at = Some(value.parse().map_err(|_| "invalid save tick")?)
                }
                "--save-out" => parsed.save_out = Some(value.into()),
                "--story" if matches!(value.as_str(), "on" | "off" | "no-beasts") => {
                    parsed.story = value
                }
                "--steward" if matches!(value.as_str(), "on" | "off") => {
                    parsed.steward = value == "on"
                }
                "--neighbours" if matches!(value.as_str(), "on" | "off") => {
                    parsed.neighbours = value
                }
                _ => return Err(format!("unknown colony probe argument {flag} {value}")),
            }
        }
        if parsed.seeds.is_empty()
            || !(1..=MAX_DAYS).contains(&parsed.days)
            || !(1..=8).contains(&parsed.workers)
        {
            return Err(format!(
                "colony probe: nonempty seeds, days 1..={MAX_DAYS}, workers 1..=8"
            ));
        }
        match (parsed.save_at, &parsed.save_out) {
            (None, None) => {}
            (Some(at), Some(_))
                if parsed.seeds.end - parsed.seeds.start == 1
                    && (1..=parsed.days * DAY).contains(&at) => {}
            _ => return Err(
                "colony probe: --save-at TICK (1..=days*1200) needs --save-out FILE and one seed"
                    .into(),
            ),
        }
        parsed.b4 = match (observe, manifest, digest) {
            (false, None, None) => None,
            (true, Some(path), Some(hash)) => Some(super::b4::Config::load(&path, &hash)?),
            _ => return Err(
                "B4 needs --b4-observe, --b4-manifest PATH and --b4-manifest-sha256 HEX together"
                    .into(),
            ),
        };
        if mux2_observe != parsed.mux2_policy.is_some() {
            return Err("M-UX2 observer requires explicit policy SHA256".into());
        }
        if mux2_observe
            && (!parsed.steward
                || parsed.defence.is_none()
                || parsed.commands.is_some()
                || parsed.story != "on"
                || parsed.neighbours != "on"
                || parsed.days != 48)
        {
            return Err("M-UX2 requires 48 days, steward on, explicit defence arm, story/neighbours on and no player script".into());
        }
        Ok(parsed)
    }
}

/// One scripted command entry: its tick and its JSON object.
#[derive(Debug, Clone)]
pub struct ScriptEntry {
    /// Tick before whose systems it is applied.
    pub tick: u64,
    /// The JSON object (concrete or with `"resolve"`).
    pub spec: Value,
}

/// Read a command script.
pub fn load_script(path: &std::path::Path) -> Result<Vec<ScriptEntry>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let value: Value =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let list = value.as_array().ok_or("a command script is a JSON array")?;
    let mut out = Vec::new();
    for spec in list {
        let tick = spec["tick"].as_u64().ok_or("every entry needs a tick")?;
        out.push(ScriptEntry {
            tick,
            spec: spec.clone(),
        });
    }
    out.sort_by_key(|e| e.tick);
    Ok(out)
}

fn field(spec: &Value, name: &str) -> Result<u32, String> {
    spec[name]
        .as_u64()
        .map(|v| v as u32)
        .ok_or_else(|| format!("{}: missing {name}", spec["cmd"]))
}

/// Whether `t` can be walked to from the hearth `h` (M3: the far side of the
/// river or a hill pocket is not; every tile counts before the nav map exists).
pub fn reachable_from(engine: &SimEngine, h: (u32, u32), t: (u32, u32)) -> bool {
    let nav = &engine.resources.nav;
    !nav.is_built() || nav.reachable(h, t)
}

/// The 15 (or `count`) trees nearest the hearth that can be walked to, by
/// Chebyshev distance, ties `(y, x)`.
pub fn nearest_trees(engine: &SimEngine, count: usize) -> Vec<(u32, u32)> {
    let Some(h) = hearth(&engine.resources) else {
        return Vec::new();
    };
    let mut trees: Vec<(u32, u32)> = engine
        .resources
        .colony
        .trees
        .keys()
        .copied()
        .filter(|t| reachable_from(engine, h, *t))
        .collect();
    trees.sort_by_key(|t| (chebyshev(*t, h), t.1, t.0));
    trees.truncate(count);
    trees
}

/// The `count` standing trees nearest the hearth that carry no mark yet, by
/// Chebyshev distance, ties `(y, x)` (M3 soak: chop marks renewed every 2 days).
pub fn nearest_unmarked_trees(engine: &SimEngine, count: usize) -> Vec<(u32, u32)> {
    let Some(h) = hearth(&engine.resources) else {
        return Vec::new();
    };
    let c = &engine.resources.colony;
    let mut trees: Vec<(u32, u32)> = c
        .trees
        .keys()
        .copied()
        .filter(|t| !c.designations.contains_key(t) && reachable_from(engine, h, *t))
        .collect();
    trees.sort_by_key(|t| (chebyshev(*t, h), t.1, t.0));
    trees.truncate(count);
    trees
}

/// The `count` resource nodes of `kind` nearest the hearth that can be walked
/// to, by Chebyshev distance, ties `(y, x)` (M2-U: "the 2 nearest boulders and 1 outcrop").
pub fn nearest_nodes(engine: &SimEngine, kind: NodeKind, count: usize) -> Vec<(u32, u32)> {
    let Some(h) = hearth(&engine.resources) else {
        return Vec::new();
    };
    let mut nodes: Vec<(u32, u32)> = engine
        .resources
        .colony
        .nodes
        .iter()
        .filter(|(tile, node)| node.kind == kind && reachable_from(engine, h, **tile))
        .map(|(tile, _)| *tile)
        .collect();
    nodes.sort_by_key(|t| (chebyshev(*t, h), t.1, t.0));
    nodes.truncate(count);
    nodes
}

fn zoneable(engine: &SimEngine, t: (u32, u32)) -> bool {
    let r = &engine.resources;
    let grid = &r.tile_grid;
    t.0 < grid.width
        && t.1 < grid.height
        && !matches!(
            grid.terrain_type[grid.idx(t.0, t.1)],
            sim_core::TerrainType::River | sim_core::TerrainType::Mountain
        )
        && !under_building(r, t)
        && !r.colony.zone_of_tile.contains_key(&t)
        && hearth(r).is_none_or(|h| reachable_from(engine, h, t))
}

/// Chebyshev rings around `origin`, `(y, x)` ascending within a ring (7.4 order).
fn ring_order(origin: (u32, u32), max: u32) -> impl Iterator<Item = (u32, u32)> {
    (0..=max).flat_map(move |r| {
        let (cx, cy) = (i64::from(origin.0), i64::from(origin.1));
        let r = i64::from(r);
        ((cy - r)..=(cy + r)).flat_map(move |y| {
            ((cx - r)..=(cx + r)).filter_map(move |x| {
                ((x - cx).abs().max((y - cy).abs()) == r && x >= 0 && y >= 0)
                    .then_some((x as u32, y as u32))
            })
        })
    })
}

/// The stockpile block (goal 10.1): `size × size`, its corner nearest the
/// hearth `offset` tiles east of it, extending east and south; if any tile is
/// not zoneable (M3: or not reachable from the hearth), the corner moves
/// through the 7.4 ring order around that point until every tile is. Returns
/// `(x0, y0, x1, y1)`.
pub fn stockpile_block(engine: &SimEngine, size: u32, offset: u32) -> Option<(u32, u32, u32, u32)> {
    let h = hearth(&engine.resources)?;
    let start = (h.0 + offset, h.1);
    ring_order(start, 40).find_map(|(x, y)| {
        let all = (y..y + size).all(|ty| (x..x + size).all(|tx| zoneable(engine, (tx, ty))));
        all.then_some((x, y, x + size - 1, y + size - 1))
    })
}

/// The hut spot (goal 10.1): the valid top-left whose footprint centre lies
/// south of the hearth (centre y > hearth y), nearest the hearth by the
/// centre's Chebyshev distance, ties `(y, x)` of the top-left; `avoid` tiles
/// (the stockpile block resolved in the same script) count as blocked.
pub fn hut_spot(engine: &SimEngine, avoid: &[(u32, u32)]) -> Option<(u32, u32)> {
    blueprint_spot(engine, BlueprintKind::Hut, avoid)
}

/// The spot of a blueprint of `kind` by the hut rule (centre south of the
/// hearth, nearest by the centre's Chebyshev distance, ties `(y, x)` of the
/// top-left), whose footprint and (for a workshop) work tile avoid `avoid`.
pub fn blueprint_spot(
    engine: &SimEngine,
    kind: BlueprintKind,
    avoid: &[(u32, u32)],
) -> Option<(u32, u32)> {
    let h = hearth(&engine.resources)?;
    let (w, hgt) = engine
        .resources
        .rules
        .colony
        .map_or((3, 3), |r| kind.plan(&r).0);
    let grid = &engine.resources.tile_grid;
    let mut best: Option<(SpotKey, Tile)> = None;
    for y in h.1.saturating_sub(40)..(h.1 + 40).min(grid.height) {
        for x in h.0.saturating_sub(40)..(h.0 + 40).min(grid.width) {
            let centre = (x + w / 2, y + hgt / 2);
            if centre.1 <= h.1 {
                continue;
            }
            if check_blueprint(&engine.resources, kind, x, y).is_err()
                || !reachable_from(engine, h, centre)
            {
                continue;
            }
            let work = work_tile_of((x, y), (w, hgt));
            let covers_avoid = avoid.iter().any(|t| {
                ((x..x + w).contains(&t.0) && (y..y + hgt).contains(&t.1))
                    || (kind.is_workshop() && *t == work)
            });
            if covers_avoid {
                continue;
            }
            let key = (chebyshev(centre, h), y, x);
            if best.is_none_or(|(b, _)| key < b) {
                best = Some((key, (x, y)));
            }
        }
    }
    best.map(|(_, spot)| spot)
}

/// The tiles a placed blueprint of `kind` at `(x, y)` takes from later
/// placements of the same script tick: its footprint and its work tile.
fn blueprint_tiles(engine: &SimEngine, kind: BlueprintKind, x: u32, y: u32) -> Vec<(u32, u32)> {
    let (w, h) = engine
        .resources
        .rules
        .colony
        .map_or((3, 3), |r| kind.plan(&r).0);
    let mut out: Vec<(u32, u32)> = (y..y + h)
        .flat_map(|ty| (x..x + w).map(move |tx| (tx, ty)))
        .collect();
    if kind.is_workshop() {
        out.push(work_tile_of((x, y), (w, h)));
    }
    out
}

/// Every tile of the `w × h` box with its top-left at `at`.
fn box_tiles(at: (u32, u32), w: u32, h: u32) -> Vec<(u32, u32)> {
    (at.1..at.1 + h)
        .flat_map(|y| (at.0..at.0 + w).map(move |x| (x, y)))
        .collect()
}

/// The top-left of a `w × h` box for a walled building (M3 scripts): every
/// tile takes a log wall (`check_space`, with the people where they stand now:
/// a wall on a person is refused), the tile below the middle of its
/// south wall is passable (the way out of the door), all reachable from the
/// hearth, none in `avoid`. Searched south of the hearth (`south`, centre y
/// below the hearth's) or on any side clear of the camp, nearest by the
/// centre's Chebyshev distance, ties `(y, x)`.
pub fn walled_spot(
    engine: &SimEngine,
    w: u32,
    h: u32,
    south: bool,
    avoid: &[(u32, u32)],
) -> Option<(u32, u32)> {
    let hc = hearth(&engine.resources)?;
    let r = &engine.resources;
    let people: std::collections::BTreeSet<(u32, u32)> = engine
        .world
        .query::<&sim_core::components::Position>()
        .iter()
        .map(|(_, p)| (p.x, p.y))
        .collect();
    let fits = |t: (u32, u32)| {
        sim_systems::commands::check_space(r, &people, BlueprintKind::LogWall, t).is_ok()
            && !avoid.contains(&t)
            && reachable_from(engine, hc, t)
    };
    let mut candidates: Vec<(SpotKey, Tile)> = Vec::new();
    for y in hc.1.saturating_sub(40)..(hc.1 + 40).min(r.tile_grid.height.saturating_sub(h + 1)) {
        for x in hc.0.saturating_sub(40)..(hc.0 + 40).min(r.tile_grid.width.saturating_sub(w)) {
            let centre = (x + w / 2, y + h / 2);
            // South: below the hearth; otherwise any side, clear of the camp (3 tiles).
            let side = if south {
                centre.1 > hc.1 + 1
            } else {
                chebyshev(centre, hc) > 3 + w.max(h) / 2
            };
            if !side {
                continue;
            }
            let door_out = (x + w / 2, y + h);
            if box_tiles((x, y), w, h).into_iter().all(fits)
                && sim_systems::runtime::nav::passable(r, door_out)
                && !avoid.contains(&door_out)
            {
                candidates.push(((chebyshev(centre, hc), y, x), (x, y)));
            }
        }
    }
    candidates.sort_unstable();
    // The nearest box whose walls (impassable from placement) cut nothing off:
    // with them in place every wall tile is still reachable from the hearth and
    // the hearth's region loses no more than the box itself (DECISIONS D14).
    candidates
        .into_iter()
        .map(|(_, at)| at)
        .find(|at| !cuts_off(engine, hc, *at, w, h))
}

/// Whether walls round the `w × h` box at `at` (a door in the middle of the
/// south wall) would cut part of the hearth's region off, or leave a door, a
/// door site or a bed (built or a site) that the hearth reaches now out of its
/// reach — a box set against another building's door seals that building
/// (M3 evaluation seeds 407 and 410, DECISIONS D17).
fn cuts_off(engine: &SimEngine, hc: (u32, u32), at: (u32, u32), w: u32, h: u32) -> bool {
    let nav = &engine.resources.nav;
    if !nav.is_built() {
        return false;
    }
    let region_size = |n: &sim_core::nav::NavState| {
        let home = n.region_of(hc);
        let map = n.map();
        (0..map.height())
            .flat_map(|y| (0..map.width()).map(move |x| (x, y)))
            .filter(|t| n.region_of(*t) == home)
            .count()
    };
    let before = region_size(nav);
    let mut map = nav.map().clone();
    let (x1, y1) = (at.0 + w - 1, at.1 + h - 1);
    let door = (at.0 + w / 2, y1);
    let walls: Vec<(u32, u32)> = box_tiles(at, w, h)
        .into_iter()
        .filter(|t| t.0 == at.0 || t.0 == x1 || t.1 == at.1 || t.1 == y1)
        .collect();
    for t in &walls {
        let cost = if *t == door {
            sim_core::nav::COST_DOOR
        } else {
            sim_core::nav::IMPASSABLE
        };
        map.set(*t, cost);
    }
    let mut after = sim_core::nav::NavState::default();
    after.install(map);
    let lost = before.saturating_sub(region_size(&after));
    let r = &engine.resources;
    let grid = &r.tile_grid;
    let doors = (0..grid.height)
        .flat_map(|y| (0..grid.width).map(move |x| (x, y)))
        .filter(|t| grid.is_door(grid.idx(t.0, t.1)));
    let sites = r
        .colony
        .space_sites
        .iter()
        .filter(|(_, k)| {
            matches!(
                k.definition().completion,
                sim_core::colony::content::CompletionCategory::Door
                    | sim_core::colony::content::CompletionCategory::Bed
            )
        })
        .map(|(t, _)| *t);
    let kept: Vec<(u32, u32)> = doors
        .chain(sites)
        .chain(r.colony.beds.keys().copied())
        .filter(|t| !walls.contains(t) && nav.reachable(hc, *t))
        .collect();
    lost > (w * h) as usize
        || walls.iter().any(|t| !after.reachable(hc, *t))
        || kept.iter().any(|t| !after.reachable(hc, *t))
}

/// The house of the M3-U script: a door in the middle of the south wall,
/// log walls round the `w × h` box, `beds` bedrolls on the interior's first
/// tiles (row by row), a packed floor on the rest.
pub fn house_commands(at: (u32, u32), w: u32, h: u32, beds: usize) -> Vec<Command> {
    let (x0, y0) = at;
    let (x1, y1) = (x0 + w - 1, y0 + h - 1);
    let mut out = vec![
        Command::PlaceBlueprint {
            kind: BlueprintKind::Door,
            x: x0 + w / 2,
            y: y1,
        },
        Command::PlaceRect {
            kind: BlueprintKind::LogWall,
            x0,
            y0,
            x1,
            y1,
            hollow: true,
        },
    ];
    let inside: Vec<(u32, u32)> = (y0 + 1..y1)
        .flat_map(|y| (x0 + 1..x1).map(move |x| (x, y)))
        .collect();
    for t in inside.iter().take(beds) {
        out.push(Command::PlaceBlueprint {
            kind: BlueprintKind::Bedroll,
            x: t.0,
            y: t.1,
        });
    }
    out.push(Command::PlaceRect {
        kind: BlueprintKind::PackedFloor,
        x0: x0 + 1,
        y0: y0 + 1,
        x1: x1 - 1,
        y1: y1 - 1,
        hollow: false,
    });
    out
}

/// A walled storehouse: a `size × size` stockpile zone inside log walls (the
/// box with its top-left at `at` is `size + 2` square) with a south door.
pub fn storehouse_commands(at: (u32, u32), size: u32) -> Vec<Command> {
    let (x0, y0) = at;
    let (x1, y1) = (x0 + size + 1, y0 + size + 1);
    vec![
        Command::AddStockpile {
            x0: x0 + 1,
            y0: y0 + 1,
            x1: x1 - 1,
            y1: y1 - 1,
        },
        Command::PlaceBlueprint {
            kind: BlueprintKind::Door,
            x: x0 + (size + 2) / 2,
            y: y1,
        },
        Command::PlaceRect {
            kind: BlueprintKind::LogWall,
            x0,
            y0,
            x1,
            y1,
            hollow: true,
        },
    ]
}

/// A dug pocket for the M3-U script: the top-left of a `size × size` block of
/// undug hill (off the map edge) ringed by undug hill on its four sides except
/// one "mouth" tile in the middle of a side, which is undug hill itself with
/// passable ground beyond it reachable from the hearth; within `within` of the
/// hearth, the nearest by the block centre's Chebyshev distance, ties `(y, x)`.
/// Dug out, the block and its mouth are a room once a door closes the mouth.
pub fn hill_pocket(engine: &SimEngine, size: u32, within: u32) -> Option<((u32, u32), (u32, u32))> {
    let hc = hearth(&engine.resources)?;
    let r = &engine.resources;
    let hill = |t: (u32, u32)| sim_systems::runtime::jobs::space::diggable(r, t);
    let open =
        |t: (u32, u32)| sim_systems::runtime::nav::passable(r, t) && reachable_from(engine, hc, t);
    let (w, h) = (r.tile_grid.width, r.tile_grid.height);
    let mut best: Option<(SpotKey, (Tile, Tile))> = None;
    for y in hc.1.saturating_sub(within).max(2)..(hc.1 + within).min(h.saturating_sub(size + 2)) {
        for x in hc.0.saturating_sub(within).max(2)..(hc.0 + within).min(w.saturating_sub(size + 2))
        {
            let centre = (x + size / 2, y + size / 2);
            let key = (chebyshev(centre, hc), y, x);
            if chebyshev(centre, hc) > within || best.is_some_and(|(b, _)| key >= b) {
                continue;
            }
            if !box_tiles((x, y), size, size).into_iter().all(hill) {
                continue;
            }
            // The ring around the block, and the candidate mouths with their outside tile.
            let mid = size / 2;
            let sides = [
                ((x + mid, y - 1), (x + mid, y - 2)),
                ((x + mid, y + size), (x + mid, y + size + 1)),
                ((x - 1, y + mid), (x - 2, y + mid)),
                ((x + size, y + mid), (x + size + 1, y + mid)),
            ];
            let ring: Vec<(u32, u32)> = box_tiles((x - 1, y - 1), size + 2, size + 2)
                .into_iter()
                .filter(|t| t.0 == x - 1 || t.0 == x + size || t.1 == y - 1 || t.1 == y + size)
                .collect();
            for (mouth, beyond) in sides {
                let sealed = ring
                    .iter()
                    .all(|t| *t == mouth || !sim_systems::runtime::nav::passable(r, *t));
                if sealed && hill(mouth) && open(beyond) {
                    best = Some((key, ((x, y), mouth)));
                    break;
                }
            }
        }
    }
    best.map(|(_, found)| found)
}

/// The mouth of the dug pocket: the tile of the run's one-tile dig order,
/// once every dug order is dug out.
pub fn pocket_mouth(engine: &SimEngine) -> Option<(u32, u32)> {
    let g = &engine.resources.tile_grid;
    let mut mouth = None;
    for r in &engine.resources.colony.command_log {
        if let (Command::DesignateDig { x0, y0, x1, y1 }, true) = (&r.command, r.result.accepted) {
            for y in *y0.min(y1)..=*y0.max(y1) {
                for x in *x0.min(x1)..=*x0.max(x1) {
                    if g.terrain_type[g.idx(x, y)] == sim_core::TerrainType::Hill
                        && !g.is_dug(g.idx(x, y))
                    {
                        return None;
                    }
                }
            }
            if x0 == x1 && y0 == y1 {
                mouth = Some((*x0, *y0));
            }
        }
    }
    mouth
}

/// The workshop of `kind` with the lowest id.
pub fn workshop_of(engine: &SimEngine, kind: BlueprintKind) -> Option<u32> {
    engine
        .resources
        .colony
        .workshops
        .values()
        .find(|shop| shop.kind == kind)
        .map(|shop| shop.id)
}

/// M4-U: the teacher and the learner of an order for `node` (see `resolve`).
pub fn teach_pair(engine: &SimEngine, node: u8) -> Option<(u64, u64)> {
    use sim_core::colony::knowledge::{gates, Knowledge};
    let mut people: Vec<(u64, bool, Knowledge)> = engine
        .world
        .query::<(&Agent, Option<&Child>, Option<&Knowledge>)>()
        .iter()
        .map(|(_, (a, c, k))| (a.id, c.is_none(), k.cloned().unwrap_or_default()))
        .collect();
    people.sort_by_key(|p| p.0);
    let teach = gates().apprenticeship();
    let teacher = people
        .iter()
        .filter(|p| p.2.practises(node))
        .min_by_key(|p| (p.2.practice() & teach == 0, p.0))?
        .0;
    let learner = people
        .iter()
        .find(|p| p.1 && p.0 != teacher && !p.2.practises(node))?
        .0;
    Some((teacher, learner))
}

/// M4-U: every clay bank within `within` (Chebyshev) of the camp hearth, `(y, x)` order.
pub fn clay_banks_near(engine: &SimEngine, within: u32) -> Vec<(u32, u32)> {
    let r = &engine.resources;
    let Some(camp) = sim_systems::worldgen::colony::hearth(r) else {
        return Vec::new();
    };
    let mut out: Vec<(u32, u32)> = r
        .colony
        .nodes
        .iter()
        .filter(|(t, n)| {
            n.kind == sim_core::colony::NodeKind::ClayBank
                && t.0.abs_diff(camp.0).max(t.1.abs_diff(camp.1)) <= within
                && !r.colony.designations.contains_key(t)
        })
        .map(|(t, _)| *t)
        .collect();
    out.sort_by_key(|t| (t.1, t.0));
    out
}

/// The adult (no `Child`, no `Elder`) of rank `rank` by `AgentId`.
pub fn adult_of_rank(engine: &SimEngine, rank: usize) -> Option<u64> {
    let mut ids: Vec<u64> = engine
        .world
        .query::<(&Agent, Option<&Child>, Option<&Elder>)>()
        .iter()
        .filter(|(_, (_, c, e))| c.is_none() && e.is_none())
        .map(|(_, (a, _, _))| a.id)
        .collect();
    ids.sort_unstable();
    ids.get(rank).copied()
}

/// Whether a script entry's `"after"` condition holds (`"workshop:<kind>"`:
/// a finished workshop of that kind exists; M3 `"pocket_dug"`: the dug pocket's
/// orders are all dug); entries without one are ready.
pub fn entry_ready(engine: &SimEngine, spec: &Value) -> bool {
    match spec["after"].as_str() {
        None => true,
        Some("pocket_dug") => pocket_mouth(engine).is_some(),
        // M5: a wolf pack is on the map; none is and someone is still drafted.
        Some("wolves") => engine.resources.colony.wildlife.wolves().next().is_some(),
        // M5.5: a wave waits at the hearth; a caravan trades there and has not traded yet.
        Some("migrants_waiting") => engine.resources.colony.neighbours.waiting_wave().is_some(),
        Some("caravan_trading") => engine
            .resources
            .colony
            .neighbours
            .trading_caravan()
            .is_some_and(|c| c.trades == 0),
        Some("no_wolves") => {
            engine.resources.colony.wildlife.wolves().next().is_none()
                && engine
                    .world
                    .query::<&sim_core::colony::people::Drafted>()
                    .iter()
                    .next()
                    .is_some()
        }
        Some(cond) => match (cond.strip_prefix("workshop:"), cond.strip_prefix("knows:")) {
            (Some(kind), _) => BlueprintKind::from_name(kind)
                .and_then(|k| workshop_of(engine, k))
                .is_some(),
            // M4: someone living practises the knowledge node.
            (_, Some(node)) => sim_core::colony::knowledge::id(node).is_some_and(|id| {
                engine
                    .world
                    .query::<&sim_core::colony::knowledge::Knowledge>()
                    .iter()
                    .any(|(_, k)| k.practises(id))
            }),
            _ => false,
        },
    }
}

fn bill_mode(spec: &Value) -> Result<BillMode, String> {
    let n = spec["count"].as_u64().ok_or("a bill needs a count")? as u16;
    match spec["mode"].as_str().unwrap_or("make") {
        "make" => Ok(BillMode::Make(n)),
        "maintain" => Ok(BillMode::Maintain(n)),
        other => Err(format!("unknown bill mode {other}")),
    }
}

/// The M55-U trade (goal §10): with the trading caravan that has not traded yet, give every flint blade on the
/// stockpile cells above `keep` (stacks in tile order) and take the goods the balance allows — the colony's unknown
/// artifacts first, then by unit value (highest first), then the goods order — as many of each as still fit.
pub fn sell_blades(engine: &SimEngine, keep: u16) -> Option<Command> {
    use sim_core::colony::values::value;
    use sim_systems::runtime::neighbours::trade;
    let res = &engine.resources;
    let c = res
        .colony
        .neighbours
        .trading_caravan()
        .filter(|c| c.trades == 0)?;
    let rule = sim_systems::runtime::neighbours::rule(res)?;
    let blades: Vec<((u32, u32), u16, u8)> = res
        .colony
        .ground_items
        .iter()
        .filter(|(t, s)| s.kind == ItemKind::FlintBlade && res.colony.zone_of_tile.contains_key(*t))
        .map(|(t, s)| (*t, s.count, s.quality))
        .collect();
    let total: u16 = blades.iter().map(|b| b.1).sum();
    let mut sell = total.saturating_sub(keep);
    if sell == 0 {
        return None;
    }
    let mut give = Vec::new();
    let mut give_value = 0u64;
    for (t, n, q) in blades {
        if sell == 0 {
            break;
        }
        let k = n.min(sell);
        sell -= k;
        give.push((t.0, t.1, k));
        give_value += u64::from(value(ItemKind::FlintBlade, q)) * u64::from(k);
    }
    // The take budget at 100 %: take × sell ≤ give × buy.
    let mut budget =
        give_value * u64::from(rule.buy_permille) / u64::from(rule.sell_permille.max(1));
    let practice = trade::colony_practice(&engine.world);
    let unknown = |kind: ItemKind| {
        let nodes = trade::producing_nodes(kind);
        !nodes.is_empty()
            && nodes
                .iter()
                .any(|n| practice & sim_core::colony::knowledge::bit(*n) == 0)
    };
    let mut order: Vec<(bool, std::cmp::Reverse<u32>, usize)> = c
        .goods
        .iter()
        .enumerate()
        .map(|(i, g)| {
            (
                !unknown(g.kind),
                std::cmp::Reverse(value(g.kind, g.quality)),
                i,
            )
        })
        .collect();
    order.sort_unstable();
    let mut take = Vec::new();
    for (_, std::cmp::Reverse(unit), i) in order {
        let g = c.goods[i];
        let n = (budget / u64::from(unit.max(1))).min(u64::from(g.count)) as u16;
        if n > 0 {
            take.push((i as u16, n));
            budget -= u64::from(unit) * u64::from(n);
        }
    }
    Some(Command::Trade {
        caravan: c.id,
        give,
        take,
    })
}

/// The U-script (goal 10.1) resolved for `engine` (state at tick 360).
pub fn u_script_commands(engine: &SimEngine) -> Vec<Command> {
    let mut out = vec![Command::DesignateChopTiles {
        tiles: nearest_trees(engine, 15),
    }];
    let block = stockpile_block(engine, 4, 3);
    let mut avoid = Vec::new();
    if let Some((x0, y0, x1, y1)) = block {
        out.push(Command::AddStockpile { x0, y0, x1, y1 });
        avoid = (y0..=y1)
            .flat_map(|y| (x0..=x1).map(move |x| (x, y)))
            .collect();
    }
    if let Some((x, y)) = hut_spot(engine, &avoid) {
        out.push(Command::PlaceBlueprint {
            kind: BlueprintKind::Hut,
            x,
            y,
        });
    }
    out
}

/// Turn one script entry into concrete commands (resolving against `engine`).
/// `pending_avoid` carries tiles of a stockpile resolved earlier at the same tick.
pub fn resolve(
    engine: &SimEngine,
    spec: &Value,
    pending_avoid: &mut Vec<(u32, u32)>,
) -> Result<Vec<Command>, String> {
    if spec["source"].as_str() == Some("Steward") {
        let rule = u16::try_from(spec["rule"].as_u64().ok_or("Steward source needs rule")?)
            .map_err(|_| "invalid rule")?;
        let phase = if sim_systems::runtime::steward::defence::is_rule(rule) {
            "before_flight"
        } else {
            "after_assignment"
        };
        if spec["phase"].as_str() != Some(phase) {
            return Err(format!("Steward source rule {rule} requires {phase} phase"));
        }
        let mut inner = spec.clone();
        if let Some(object) = inner.as_object_mut() {
            object.remove("source");
        }
        return resolve(engine, &inner, pending_avoid).map(|commands| {
            commands
                .into_iter()
                .map(|command| Command::Steward {
                    rule,
                    command: Box::new(command),
                })
                .collect()
        });
    }
    let name = spec["cmd"].as_str().ok_or("every entry needs a cmd")?;
    let rect = |s: &Value| -> Result<(u32, u32, u32, u32), String> {
        Ok((
            field(s, "x0")?,
            field(s, "y0")?,
            field(s, "x1")?,
            field(s, "y1")?,
        ))
    };
    let resolve_kind = spec["resolve"].as_str();
    Ok(match (name, resolve_kind) {
        ("designate_chop_tiles", Some("nearest_trees")) => {
            let count = spec["count"].as_u64().unwrap_or(15) as usize;
            vec![Command::DesignateChopTiles {
                tiles: nearest_trees(engine, count),
            }]
        }
        ("designate_chop_tiles", Some("nearest_unmarked_trees")) => {
            let count = spec["count"].as_u64().unwrap_or(15) as usize;
            let tiles = nearest_unmarked_trees(engine, count);
            if tiles.is_empty() {
                Vec::new()
            } else {
                vec![Command::DesignateChopTiles { tiles }]
            }
        }
        ("add_stockpile", Some("stockpile_east")) => {
            let size = spec["size"].as_u64().unwrap_or(4) as u32;
            let offset = spec["offset"].as_u64().unwrap_or(3) as u32;
            match stockpile_block(engine, size, offset) {
                Some((x0, y0, x1, y1)) => {
                    pending_avoid.extend((y0..=y1).flat_map(|y| (x0..=x1).map(move |x| (x, y))));
                    vec![Command::AddStockpile { x0, y0, x1, y1 }]
                }
                None => Vec::new(),
            }
        }
        ("place_blueprint", Some("south_of_hearth")) => {
            let kind = BlueprintKind::from_name(spec["kind"].as_str().unwrap_or("hut"))
                .ok_or("unknown blueprint kind")?;
            match blueprint_spot(engine, kind, pending_avoid) {
                Some((x, y)) => {
                    pending_avoid.extend(blueprint_tiles(engine, kind, x, y));
                    vec![Command::PlaceBlueprint { kind, x, y }]
                }
                None => Vec::new(),
            }
        }
        ("order_teach", Some("single_holder")) => {
            // M4-U day 2: the node's teacher is its holder (the one holder while
            // it is at risk; else the lowest AgentId among holders, those with
            // instruction first); the learner the lowest-AgentId adult without it.
            let node = sim_core::colony::knowledge::id(spec["knowledge"].as_str().unwrap_or(""))
                .ok_or("order_teach needs a knowledge node")?;
            match teach_pair(engine, node) {
                Some((teacher, learner)) => vec![Command::OrderTeach {
                    teacher,
                    learner,
                    knowledge: node,
                }],
                None => Vec::new(),
            }
        }
        ("debug_kill", Some("holders_of")) => {
            // M4 F10 fixture: every living holder of the node dies (test only).
            let node = sim_core::colony::knowledge::id(spec["knowledge"].as_str().unwrap_or(""))
                .ok_or("debug_kill needs a knowledge node")?;
            let mut ids: Vec<u64> = engine
                .world
                .query::<(&Agent, &sim_core::colony::knowledge::Knowledge)>()
                .iter()
                .filter(|(_, (_, k))| k.practises(node))
                .map(|(_, (a, _))| a.id)
                .collect();
            ids.sort_unstable();
            ids.into_iter()
                .map(|agent| Command::DebugKill { agent })
                .collect()
        }
        // M5.5 (the eureka fixture): items on the first stockpile cell (tile order).
        ("debug_give", Some("first_stockpile")) => {
            let kind = spec["item"]
                .as_str()
                .and_then(ItemKind::from_name)
                .ok_or("debug_give needs an item")?;
            let count = spec["count"].as_u64().unwrap_or(1) as u16;
            engine
                .resources
                .colony
                .zone_of_tile
                .keys()
                .next()
                .map(|&(x, y)| Command::DebugGive { kind, count, x, y })
                .into_iter()
                .collect()
        }
        ("designate_clay", Some("clay_banks_near")) => {
            let within = spec["within"].as_u64().unwrap_or(24) as u32;
            clay_banks_near(engine, within)
                .into_iter()
                .map(|(x, y)| Command::DesignateClay {
                    x0: x,
                    y0: y,
                    x1: x,
                    y1: y,
                })
                .collect()
        }
        ("add_bill", Some("workshop_of_kind")) => {
            let kind = BlueprintKind::from_name(spec["kind"].as_str().unwrap_or(""))
                .ok_or("add_bill needs a workshop kind")?;
            let recipe = RecipeKind::from_name(spec["recipe"].as_str().unwrap_or(""))
                .ok_or("add_bill needs a recipe")?;
            match workshop_of(engine, kind) {
                Some(workshop) => vec![Command::AddBill {
                    workshop,
                    recipe,
                    mode: bill_mode(spec)?,
                }],
                None => Vec::new(),
            }
        }
        ("place_house", Some("south_of_hearth")) => {
            let w = spec["w"].as_u64().unwrap_or(7) as u32;
            let h = spec["h"].as_u64().unwrap_or(5) as u32;
            let beds = spec["beds"].as_u64().unwrap_or(4) as usize;
            match walled_spot(engine, w, h, true, pending_avoid) {
                Some(at) => {
                    pending_avoid.extend(box_tiles(at, w, h));
                    house_commands(at, w, h, beds)
                }
                None => Vec::new(),
            }
        }
        ("place_storehouse", Some(spot)) => {
            // A `size × size` stockpile inside log walls with a south door;
            // "east_of_hearth" searches from the hearth eastwards, "south_of_hearth"
            // (the second storehouse) southwards.
            let size = spec["size"].as_u64().unwrap_or(6) as u32;
            let south = spot == "south_of_hearth";
            match walled_spot(engine, size + 2, size + 2, south, pending_avoid) {
                Some(at) => {
                    pending_avoid.extend(box_tiles(at, size + 2, size + 2));
                    storehouse_commands(at, size)
                }
                None => Vec::new(),
            }
        }
        ("designate_dig", Some("hill_pocket")) => {
            let size = spec["size"].as_u64().unwrap_or(4) as u32;
            let within = spec["within"].as_u64().unwrap_or(40) as u32;
            match hill_pocket(engine, size, within) {
                Some(((x0, y0), mouth)) => vec![
                    Command::DesignateDig {
                        x0: mouth.0,
                        y0: mouth.1,
                        x1: mouth.0,
                        y1: mouth.1,
                    },
                    Command::DesignateDig {
                        x0,
                        y0,
                        x1: x0 + size - 1,
                        y1: y0 + size - 1,
                    },
                ],
                // No hill: a second walled storehouse (goal §10).
                None => match walled_spot(engine, size + 4, size + 4, true, pending_avoid) {
                    Some(at) => {
                        pending_avoid.extend(box_tiles(at, size + 4, size + 4));
                        storehouse_commands(at, size + 2)
                    }
                    None => Vec::new(),
                },
            }
        }
        ("place_blueprint", Some("pocket_mouth")) => {
            // The door of the dug pocket: on its one-tile dig order (the mouth).
            match pocket_mouth(engine) {
                Some((x, y)) => vec![Command::PlaceBlueprint {
                    kind: BlueprintKind::Door,
                    x,
                    y,
                }],
                None => Vec::new(),
            }
        }
        ("set_work_priority", Some("adult_rank")) => {
            let rank = spec["rank"].as_u64().unwrap_or(0) as usize;
            let work = WorkType::from_name(spec["work"].as_str().unwrap_or(""))
                .ok_or("set_work_priority needs a work type")?;
            match adult_of_rank(engine, rank) {
                Some(agent) => vec![Command::SetWorkPriority {
                    agent,
                    work,
                    level: field(spec, "level")? as u8,
                }],
                None => Vec::new(),
            }
        }
        ("designate_quarry", Some("nearest_nodes")) => {
            let kind = match spec["kind"].as_str().unwrap_or("boulder") {
                "outcrop" | "flint_outcrop" => NodeKind::FlintOutcrop,
                _ => NodeKind::Boulder,
            };
            let count = spec["count"].as_u64().unwrap_or(1) as usize;
            nearest_nodes(engine, kind, count)
                .into_iter()
                .map(|(x, y)| Command::DesignateQuarry {
                    x0: x,
                    y0: y,
                    x1: x,
                    y1: y,
                })
                .collect()
        }
        // M5: a hunt zone over the deer nearest the hearth (its home ground).
        ("add_hunt_zone", Some("deer_forest")) => {
            let Some(h) = hearth(&engine.resources) else {
                return Ok(Vec::new());
            };
            let reach = spec["half"].as_u64().unwrap_or(16) as u32;
            let deer = engine
                .resources
                .colony
                .wildlife
                .deer()
                .min_by_key(|a| (chebyshev(a.pos, h), a.id))
                .map(|a| a.home.unwrap_or(a.pos));
            let (w, ht) = (
                engine.resources.tile_grid.width,
                engine.resources.tile_grid.height,
            );
            deer.map_or_else(Vec::new, |c| {
                vec![Command::AddHuntZone {
                    x0: c.0.saturating_sub(reach),
                    y0: c.1.saturating_sub(reach),
                    x1: (c.0 + reach).min(w - 1),
                    y1: (c.1 + reach).min(ht - 1),
                }]
            })
        }
        // M5: draft `count` adults nearest the hearth and send them at the wolves.
        ("set_drafted", Some("draft_party")) => {
            let Some(h) = hearth(&engine.resources) else {
                return Ok(Vec::new());
            };
            let count = spec["count"].as_u64().unwrap_or(4) as usize;
            // Healthy (hunger and thirst below 60) and armed people first, then the nearest (D12).
            let mut folk: Vec<(bool, bool, u32, u64)> = engine
                .world
                .query::<(
                    &Agent,
                    &Position,
                    Option<&sim_core::components::Hunger>,
                    Option<&sim_core::components::Thirst>,
                    Option<&sim_core::colony::Tool>,
                )>()
                .without::<&Child>()
                .without::<&Elder>()
                .iter()
                .map(|(_, (a, p, hu, th, tool))| {
                    let needy =
                        hu.is_some_and(|h| h.value >= 60.0) || th.is_some_and(|t| t.value >= 60.0);
                    let armed = tool.is_some_and(|t| {
                        matches!(
                            t.item.kind,
                            ItemKind::Spear | ItemKind::StoneAxe | ItemKind::GroundAxe
                        )
                    });
                    (needy, !armed, chebyshev((p.x, p.y), h), a.id)
                })
                .collect();
            folk.sort_unstable();
            let mut wolves: Vec<(u32, u32)> = engine
                .resources
                .colony
                .wildlife
                .wolves()
                .map(|a| (chebyshev(a.pos, h), a.id))
                .collect();
            wolves.sort_unstable();
            let mut out = Vec::new();
            for (i, (_, _, _, agent)) in folk.into_iter().take(count).enumerate() {
                out.push(Command::SetDrafted {
                    agent,
                    drafted: true,
                });
                if !wolves.is_empty() {
                    out.push(Command::DraftAttack {
                        agent,
                        animal: wolves[i % wolves.len()].1,
                    });
                }
            }
            out
        }
        ("set_drafted", Some("drafted_all")) => engine
            .world
            .query::<(&Agent, &sim_core::colony::people::Drafted)>()
            .iter()
            .map(|(_, (a, _))| a.id)
            .collect::<std::collections::BTreeSet<u64>>()
            .into_iter()
            .map(|agent| Command::SetDrafted {
                agent,
                drafted: false,
            })
            .collect(),
        // M5.5 (goal §10, the M55-U script): accept every wave waiting at the hearth.
        ("accept_migrants", Some("waiting_waves")) => engine
            .resources
            .colony
            .neighbours
            .waves
            .iter()
            .filter(|w| {
                matches!(
                    w.state,
                    sim_core::colony::neighbours::VisitState::Waiting { .. }
                )
            })
            .map(|w| Command::AcceptMigrants { wave: w.id })
            .collect(),
        // M5.5: at a caravan (once each), sell every stockpiled flint blade above `keep` and take the most valuable
        // goods the balance allows, the colony's unknown artifacts first.
        ("trade", Some("sell_blades")) => {
            let keep = spec["keep"].as_u64().unwrap_or(4) as u16;
            sell_blades(engine, keep).into_iter().collect()
        }
        (_, Some(other)) => return Err(format!("unknown resolve {other}")),
        ("designate_harvest", None) => {
            let (x0, y0, x1, y1) = rect(spec)?;
            vec![Command::DesignateHarvest { x0, y0, x1, y1 }]
        }
        ("deploy_food_pot", None) => vec![Command::DeployFoodPot {
            tile: (field(spec, "x")?, field(spec, "y")?),
        }],
        ("designate_quarry", None) => {
            let (x0, y0, x1, y1) = rect(spec)?;
            vec![Command::DesignateQuarry { x0, y0, x1, y1 }]
        }
        ("designate_chop", None) => {
            let (x0, y0, x1, y1) = rect(spec)?;
            vec![Command::DesignateChop { x0, y0, x1, y1 }]
        }
        ("designate_dig", None) => {
            let (x0, y0, x1, y1) = rect(spec)?;
            vec![Command::DesignateDig { x0, y0, x1, y1 }]
        }
        ("designate_deconstruct", None) => {
            let (x0, y0, x1, y1) = rect(spec)?;
            vec![Command::DesignateDeconstruct { x0, y0, x1, y1 }]
        }
        ("place_line", None) | ("place_rect", None) => {
            let kind = BlueprintKind::from_name(spec["kind"].as_str().unwrap_or(""))
                .ok_or("place_line/place_rect needs a blueprint kind")?;
            let (x0, y0, x1, y1) = rect(spec)?;
            if name == "place_line" {
                vec![Command::PlaceLine {
                    kind,
                    x0,
                    y0,
                    x1,
                    y1,
                }]
            } else {
                vec![Command::PlaceRect {
                    kind,
                    x0,
                    y0,
                    x1,
                    y1,
                    hollow: spec["hollow"].as_bool().unwrap_or(true),
                }]
            }
        }
        ("set_room_role", None) => {
            let role = match spec["role"].as_str().unwrap_or("auto") {
                "auto" => None,
                other => {
                    Some(sim_core::rooms::RoomRole::from_name(other).ok_or("unknown room role")?)
                }
            };
            vec![Command::SetRoomRole {
                room: field(spec, "room")?,
                role,
            }]
        }
        ("cancel_area", None) => {
            let (x0, y0, x1, y1) = rect(spec)?;
            vec![Command::CancelArea { x0, y0, x1, y1 }]
        }
        ("add_stockpile", None) => {
            let (x0, y0, x1, y1) = rect(spec)?;
            vec![Command::AddStockpile { x0, y0, x1, y1 }]
        }
        ("add_housing_zone", None) => {
            let (x0, y0, x1, y1) = rect(spec)?;
            vec![Command::AddHousingZone { x0, y0, x1, y1 }]
        }
        ("remove_zone_area", None) => {
            let (x0, y0, x1, y1) = rect(spec)?;
            vec![Command::RemoveZoneArea { x0, y0, x1, y1 }]
        }
        ("designate_chop_tiles", None) => {
            let tiles = spec["tiles"]
                .as_array()
                .ok_or("designate_chop_tiles needs tiles")?
                .iter()
                .filter_map(|t| Some((t[0].as_u64()? as u32, t[1].as_u64()? as u32)))
                .collect();
            vec![Command::DesignateChopTiles { tiles }]
        }
        ("place_blueprint", None) => {
            let kind = BlueprintKind::from_name(spec["kind"].as_str().unwrap_or("hut"))
                .ok_or("unknown blueprint kind")?;
            vec![Command::PlaceBlueprint {
                kind,
                x: field(spec, "x")?,
                y: field(spec, "y")?,
            }]
        }
        ("build_template", None) => vec![Command::BuildTemplate {
            id: spec["id"]
                .as_str()
                .ok_or("build_template needs id")?
                .to_owned(),
            anchor: (field(spec, "x")?, field(spec, "y")?),
            rotation: u8::try_from(
                spec["rotation"]
                    .as_u64()
                    .ok_or("build_template needs rotation")?,
            )
            .map_err(|_| "invalid rotation")?,
            station: match &spec["station"] {
                Value::Null => None,
                Value::String(station) => Some(station.clone()),
                _ => return Err("build_template station must be a string or null".into()),
            },
        }],
        ("upgrade_building", None) => vec![Command::UpgradeBuilding {
            site: field(spec, "site")?,
        }],
        ("add_bill", None) => vec![Command::AddBill {
            workshop: field(spec, "workshop")?,
            recipe: RecipeKind::from_name(spec["recipe"].as_str().unwrap_or(""))
                .ok_or("add_bill needs a recipe")?,
            mode: bill_mode(spec)?,
        }],
        ("remove_bill", None) => vec![Command::RemoveBill {
            workshop: field(spec, "workshop")?,
            bill: field(spec, "bill")?,
        }],
        ("set_bill_mode", None) => vec![Command::SetBillMode {
            workshop: field(spec, "workshop")?,
            bill: field(spec, "bill")?,
            mode: bill_mode(spec)?,
        }],
        ("move_bill", None) => vec![Command::MoveBill {
            workshop: field(spec, "workshop")?,
            bill: field(spec, "bill")?,
            up: spec["up"].as_bool().unwrap_or(true),
        }],
        ("set_bill_suspended", None) => vec![Command::SetBillSuspended {
            workshop: field(spec, "workshop")?,
            bill: field(spec, "bill")?,
            suspended: spec["suspended"].as_bool().unwrap_or(true),
        }],
        ("set_work_priority", None) => vec![Command::SetWorkPriority {
            agent: spec["agent"]
                .as_u64()
                .ok_or("set_work_priority needs agent")?,
            work: WorkType::from_name(spec["work"].as_str().unwrap_or(""))
                .ok_or("set_work_priority needs a work type")?,
            level: field(spec, "level")? as u8,
        }],
        ("set_drafted", None) => vec![Command::SetDrafted {
            agent: spec["agent"].as_u64().ok_or("set_drafted needs agent")?,
            drafted: spec["drafted"].as_bool().unwrap_or(true),
        }],
        ("designate_clay", None) => {
            let (x0, y0, x1, y1) = rect(spec)?;
            vec![Command::DesignateClay { x0, y0, x1, y1 }]
        }
        ("designate_mine", None) => {
            let (x0, y0, x1, y1) = rect(spec)?;
            vec![Command::DesignateMine { x0, y0, x1, y1 }]
        }
        ("order_teach", None) => vec![Command::OrderTeach {
            teacher: spec["teacher"]
                .as_u64()
                .ok_or("order_teach needs teacher")?,
            learner: spec["learner"]
                .as_u64()
                .ok_or("order_teach needs learner")?,
            knowledge: field(spec, "knowledge")? as u8,
        }],
        ("cancel_teach", None) => vec![Command::CancelTeach {
            order: field(spec, "order")?,
        }],
        ("debug_give", None) => vec![Command::DebugGive {
            kind: spec["item"]
                .as_str()
                .and_then(ItemKind::from_name)
                .ok_or("debug_give needs an item")?,
            count: spec["count"].as_u64().unwrap_or(1) as u16,
            x: field(spec, "x")?,
            y: field(spec, "y")?,
        }],
        ("debug_kill", None) => vec![Command::DebugKill {
            agent: spec["agent"].as_u64().ok_or("debug_kill needs agent")?,
        }],
        // M5 (ADR 0028, 0029).
        ("draft_move", None) => vec![Command::DraftMove {
            agent: spec["agent"].as_u64().ok_or("draft_move needs agent")?,
            x: field(spec, "x")?,
            y: field(spec, "y")?,
        }],
        ("draft_attack", None) => vec![Command::DraftAttack {
            agent: spec["agent"].as_u64().ok_or("draft_attack needs agent")?,
            animal: field(spec, "animal")?,
        }],
        ("draft_attack_person", None) => vec![Command::DraftAttackPerson {
            agent: spec["agent"]
                .as_u64()
                .ok_or("draft_attack_person needs agent")?,
            target: spec["target"]
                .as_u64()
                .ok_or("draft_attack_person needs target")?,
        }],
        ("designate_capture", None) => vec![Command::DesignateCapture {
            animal: field(spec, "animal")?,
        }],
        ("designate_slaughter", None) => vec![Command::DesignateSlaughter {
            animal: field(spec, "animal")?,
        }],
        ("designate_hunt", None) => vec![Command::DesignateHunt {
            animal: field(spec, "animal")?,
        }],
        ("add_hunt_zone", None) => {
            let (x0, y0, x1, y1) = rect(spec)?;
            vec![Command::AddHuntZone { x0, y0, x1, y1 }]
        }
        ("cancel_hunt", None) => {
            let (x0, y0, x1, y1) = rect(spec)?;
            vec![Command::CancelHunt { x0, y0, x1, y1 }]
        }
        ("set_steward_defence", None) => vec![Command::SetStewardDefence {
            on: spec["on"].as_bool().ok_or("set_steward_defence needs on")?,
        }],
        (
            name @ ("set_chieftain_mode" | "order_build" | "order_food_stock" | "order_work_zone"
            | "order_rest_first" | "order_extra_ration" | "order_escorts"
            | "order_reassign"),
            None,
        ) => {
            let variant = match name {
                "set_chieftain_mode" => "SetChieftainMode",
                "order_build" => "OrderBuild",
                "order_food_stock" => "OrderFoodStock",
                "order_rest_first" => "OrderRestFirst",
                "order_extra_ration" => "OrderExtraRation",
                "order_escorts" => "OrderEscorts",
                "order_reassign" => "OrderReassign",
                _ => "OrderWorkZone",
            };
            let object = serde_json::Map::from_iter([(variant.to_owned(), spec.clone())]);
            vec![serde_json::from_value(Value::Object(object))
                .map_err(|error| format!("invalid {name}: {error}"))?]
        }
        ("set_reserve_policy", None) => vec![Command::SetReservePolicy {
            days: spec["days"]
                .as_u64()
                .map(|d| u8::try_from(d).map_err(|_| "set_reserve_policy days"))
                .transpose()?,
        }],
        ("set_migrant_policy", None) => {
            let name = spec["policy"]
                .as_str()
                .ok_or("set_migrant_policy needs policy")?;
            let days = u8::try_from(spec["days"].as_u64().unwrap_or(0))
                .map_err(|_| "set_migrant_policy days")?;
            vec![Command::SetMigrantPolicy {
                policy: sim_core::colony::policy::MigrantPolicy::from_parts(name, days)
                    .ok_or_else(|| format!("unknown migrant policy {name}"))?,
            }]
        }
        ("set_domain_priority", None) => {
            let name = spec["domain"]
                .as_str()
                .ok_or("set_domain_priority needs domain")?;
            vec![Command::SetDomainPriority {
                domain: sim_core::colony::policy::Domain::from_name(name)
                    .ok_or_else(|| format!("unknown domain {name}"))?,
                level: u8::try_from(
                    spec["level"]
                        .as_u64()
                        .ok_or("set_domain_priority needs level")?,
                )
                .map_err(|_| "set_domain_priority level")?,
            }]
        }
        ("set_steward_extended", None) => vec![Command::SetStewardExtended {
            on: spec["on"]
                .as_bool()
                .ok_or("set_steward_extended needs on")?,
        }],
        ("zone_field", None) => {
            let (x0, y0, x1, y1) = rect(spec)?;
            let name = spec["crop"].as_str().ok_or("zone_field needs crop")?;
            let crop = sim_core::colony::content::installed_or_bundled()
                .crop_by_name(name)
                .ok_or_else(|| format!("unknown crop {name}"))?;
            vec![Command::ZoneField {
                min: (x0, y0),
                max: (x1, y1),
                crop,
            }]
        }
        ("erase_field", None) => {
            let (x0, y0, x1, y1) = rect(spec)?;
            vec![Command::EraseField {
                min: (x0, y0),
                max: (x1, y1),
            }]
        }
        ("set_field_work", None) => {
            let mode = match spec["mode"].as_str() {
                Some("auto") => sim_core::colony::cultivation::FieldWork::Auto,
                Some("now") => sim_core::colony::cultivation::FieldWork::Now,
                Some("paused") => sim_core::colony::cultivation::FieldWork::Paused,
                _ => return Err("set_field_work needs auto, now or paused mode".into()),
            };
            vec![Command::SetFieldWork {
                tile: (field(spec, "x")?, field(spec, "y")?),
                mode,
            }]
        }
        ("set_steward", None) => vec![Command::SetSteward {
            on: spec["on"].as_bool().ok_or("set_steward needs on")?,
            scope: match spec["scope"].as_str().unwrap_or("all") {
                "all" => sim_core::colony::steward::StewardScope::All,
                "housing" => sim_core::colony::steward::StewardScope::Housing,
                "food" => sim_core::colony::steward::StewardScope::Food,
                _ => return Err("invalid steward scope".into()),
            },
        }],
        ("set_dress_order", None) => vec![Command::SetDressOrder {
            on: spec["on"].as_bool().unwrap_or(true),
        }],
        ("accept_migrants", None) => vec![Command::AcceptMigrants {
            wave: field(spec, "wave")?,
        }],
        ("decline_migrants", None) => vec![Command::DeclineMigrants {
            wave: field(spec, "wave")?,
        }],
        ("trade" | "trade_from_card", None) => {
            let triple = |v: &Value| -> Option<(u32, u32, u16)> {
                let a = v.as_array()?;
                Some((
                    u32::try_from(a.first()?.as_u64()?).ok()?,
                    u32::try_from(a.get(1)?.as_u64()?).ok()?,
                    u16::try_from(a.get(2)?.as_u64()?).ok()?,
                ))
            };
            let pair = |v: &Value| -> Option<(u16, u16)> {
                let a = v.as_array()?;
                Some((
                    u16::try_from(a.first()?.as_u64()?).ok()?,
                    u16::try_from(a.get(1)?.as_u64()?).ok()?,
                ))
            };
            let list = |key: &str| spec[key].as_array().cloned().unwrap_or_default();
            let (caravan, give, take) = (
                field(spec, "caravan")?,
                list("give").iter().filter_map(triple).collect(),
                list("take").iter().filter_map(pair).collect(),
            );
            vec![match spec["card"].as_str() {
                Some(card) => Command::TradeFromCard {
                    card: card.to_owned(),
                    caravan,
                    give,
                    take,
                },
                None => Command::Trade {
                    caravan,
                    give,
                    take,
                },
            }]
        }
        (other, None) => return Err(format!("unknown command {other}")),
    })
}

fn mode_name(mode: BillMode) -> &'static str {
    match mode {
        BillMode::Make(_) => "make",
        BillMode::Maintain(_) => "maintain",
    }
}

/// A command as a concrete script entry.
pub fn command_json(tick: u64, cmd: &Command) -> Value {
    if let Command::Steward { rule, command } = cmd {
        let mut v = command_json(tick, command);
        v["source"] = json!("Steward");
        v["phase"] = json!(if sim_systems::runtime::steward::defence::source(cmd) {
            "before_flight"
        } else {
            "after_assignment"
        });
        v["rule"] = json!(rule);
        return v;
    }
    let mut v = match cmd {
        Command::Steward { .. } => return Value::Null,
        Command::SetStewardDefence { on } => json!({"on":on}),
        Command::SetStewardExtended { on } => json!({"on":on}),
        Command::SetReservePolicy { days } => json!({ "days": days }),
        Command::SetMigrantPolicy { policy } => {
            let (name, days) = policy.parts();
            json!({"policy": name, "days": days})
        }
        Command::SetDomainPriority { domain, level } => {
            json!({"domain": domain.name(), "level": level})
        }
        Command::ZoneField { min, max, crop } => {
            json!({"x0":min.0,"y0":min.1,"x1":max.0,"y1":max.1,"crop":sim_core::colony::content::installed_or_bundled().crop(*crop).map(|def|def.identity.id.as_str())})
        }
        Command::EraseField { min, max } => json!({"x0":min.0,"y0":min.1,"x1":max.0,"y1":max.1}),
        Command::SetFieldWork { tile, mode } => json!({"x":tile.0,"y":tile.1,"mode":match mode {
            sim_core::colony::cultivation::FieldWork::Auto => "auto",
            sim_core::colony::cultivation::FieldWork::Now => "now",
            sim_core::colony::cultivation::FieldWork::Paused => "paused",
        }}),
        Command::DeployFoodPot { tile } => json!({"x": tile.0, "y": tile.1}),
        Command::DivineRain | Command::DivineOmen => json!({}),
        Command::SetChieftainMode { enabled } => json!({"enabled": enabled}),
        Command::OrderReassign {
            order,
            agent,
            replacement,
        } => json!({"order":order,"agent":agent,"replacement":replacement}),
        Command::OrderRestFirst { order, agent }
        | Command::OrderExtraRation { order, agent }
        | Command::OrderEscorts { order, agent } => {
            json!({"order": order, "agent": agent})
        }
        Command::OrderBuild {
            id,
            anchor,
            rotation,
            station,
            priority,
            max_workers,
        } => {
            json!({"id": id, "anchor": anchor, "rotation": rotation, "station": station, "priority": priority, "max_workers": max_workers})
        }
        Command::OrderFoodStock { days, min_workers } => {
            json!({"days": days, "min_workers": min_workers})
        }
        Command::OrderWorkZone {
            resource,
            min,
            max,
            workers,
            days,
            return_when,
        } => {
            json!({"resource": resource, "min": min, "max": max, "workers": workers, "days": days, "return_when": return_when})
        }
        Command::SetSteward { on, scope } => {
            json!({"on": on, "scope": match scope { sim_core::colony::steward::StewardScope::All => "all", sim_core::colony::steward::StewardScope::Housing => "housing", sim_core::colony::steward::StewardScope::Food => "food" }})
        }
        Command::DesignateChop { x0, y0, x1, y1 }
        | Command::DesignateHarvest { x0, y0, x1, y1 }
        | Command::DesignateQuarry { x0, y0, x1, y1 }
        | Command::DesignateDig { x0, y0, x1, y1 }
        | Command::DesignateDeconstruct { x0, y0, x1, y1 }
        | Command::DesignateClay { x0, y0, x1, y1 }
        | Command::DesignateMine { x0, y0, x1, y1 }
        | Command::CancelArea { x0, y0, x1, y1 }
        | Command::AddStockpile { x0, y0, x1, y1 }
        | Command::AddHousingZone { x0, y0, x1, y1 }
        | Command::AddHuntZone { x0, y0, x1, y1 }
        | Command::CancelHunt { x0, y0, x1, y1 }
        | Command::RemoveZoneArea { x0, y0, x1, y1 } => {
            json!({"x0": x0, "y0": y0, "x1": x1, "y1": y1})
        }
        Command::DraftMove { agent, x, y } => json!({"agent": agent, "x": x, "y": y}),
        Command::DraftAttack { agent, animal } => json!({"agent": agent, "animal": animal}),
        Command::DraftAttackPerson { agent, target } => json!({"agent": agent, "target": target}),
        Command::DesignateHunt { animal }
        | Command::DesignateCapture { animal }
        | Command::DesignateSlaughter { animal } => json!({"animal": animal}),
        Command::SetDressOrder { on } => json!({"on": on}),
        Command::AcceptMigrants { wave } | Command::DeclineMigrants { wave } => {
            json!({"wave": wave})
        }
        Command::Trade {
            caravan,
            give,
            take,
        } => json!({"caravan": caravan, "give": give, "take": take}),
        Command::TradeFromCard {
            card,
            caravan,
            give,
            take,
        } => json!({"card": card, "caravan": caravan, "give": give, "take": take}),
        Command::DesignateChopTiles { tiles } => {
            json!({"tiles": tiles.iter().map(|t| json!([t.0, t.1])).collect::<Vec<_>>()})
        }
        Command::PlaceBlueprint { kind, x, y } => json!({"kind": kind.name(), "x": x, "y": y}),
        Command::BuildTemplate {
            id,
            anchor,
            rotation,
            station,
        } => {
            json!({"id": id, "x": anchor.0, "y": anchor.1, "rotation": rotation, "station": station})
        }
        Command::UpgradeBuilding { site } => json!({"site": site}),
        Command::SetDrafted { agent, drafted } => json!({"agent": agent, "drafted": drafted}),
        Command::AddBill {
            workshop,
            recipe,
            mode,
        } => {
            json!({"workshop": workshop, "recipe": recipe.name(), "mode": mode_name(*mode), "count": mode.count()})
        }
        Command::RemoveBill { workshop, bill } => json!({"workshop": workshop, "bill": bill}),
        Command::SetBillMode {
            workshop,
            bill,
            mode,
        } => {
            json!({"workshop": workshop, "bill": bill, "mode": mode_name(*mode), "count": mode.count()})
        }
        Command::MoveBill { workshop, bill, up } => {
            json!({"workshop": workshop, "bill": bill, "up": up})
        }
        Command::SetBillSuspended {
            workshop,
            bill,
            suspended,
        } => json!({"workshop": workshop, "bill": bill, "suspended": suspended}),
        Command::SetWorkPriority { agent, work, level } => {
            json!({"agent": agent, "work": work.name(), "level": level})
        }
        Command::PlaceLine {
            kind,
            x0,
            y0,
            x1,
            y1,
        } => json!({"kind": kind.name(), "x0": x0, "y0": y0, "x1": x1, "y1": y1}),
        Command::PlaceRect {
            kind,
            x0,
            y0,
            x1,
            y1,
            hollow,
        } => {
            json!({"kind": kind.name(), "x0": x0, "y0": y0, "x1": x1, "y1": y1, "hollow": hollow})
        }
        Command::SetRoomRole { room, role } => {
            json!({"room": room, "role": role.map_or("auto", |r| r.name())})
        }
        Command::OrderTeach {
            teacher,
            learner,
            knowledge,
        } => json!({"teacher": teacher, "learner": learner, "knowledge": knowledge}),
        Command::CancelTeach { order } => json!({"order": order}),
        Command::DebugKill { agent } => json!({"agent": agent}),
        Command::DebugGive { kind, count, x, y } => {
            json!({"item": kind.name(), "count": count, "x": x, "y": y})
        }
    };
    v["tick"] = json!(tick);
    v["cmd"] = json!(cmd.name());
    v
}

fn log_json(log: &[CommandRecord]) -> Value {
    Value::Array(
        log.iter()
            .map(|r| {
                let mut v = command_json(r.tick, &r.command);
                v["result"] = json!({
                    "accepted": r.result.accepted,
                    "count": r.result.count,
                    "reason": r.result.reason.map(|x| x.name()),
                });
                v
            })
            .collect(),
    )
}

/// FNV-1a over text.
fn fnv(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.bytes() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// The baseline fingerprint plus every colony state: trees, marks, stacks,
/// zones, footprints, reservations, ledger, tallies, jobs and loads (by AgentId).
pub fn colony_fingerprint(engine: &SimEngine) -> String {
    let c = &engine.resources.colony;
    let mut jobs: Vec<WorkerRow> = engine
        .world
        .query::<(&Agent, &Position, Option<&Job>, Option<&Carry>)>()
        .iter()
        .map(|(_, (a, p, j, k))| (a.id, j.copied(), k.copied(), (p.x, p.y)))
        .collect();
    jobs.sort_by_key(|row| row.0);
    let mut text = format!(
        "{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{}|{:?}|{:?}|{:?}",
        c.trees.keys().collect::<Vec<_>>(),
        c.designations,
        c.ground_items,
        c.zone_of_tile,
        c.occupied,
        c.reservations,
        c.item_ledger,
        c.tallies,
        jobs,
        engine.resources.building_kinds,
        engine.resources.bed_of.len(),
        c.nodes,
        c.workshops,
        // M5.5: the neighbours and their visitors.
        c.neighbours,
    );
    if engine.resources.steward.enabled
        || !engine.resources.steward.owned.is_empty()
        || engine.resources.steward.defence != Default::default()
    {
        let mut state = engine.resources.steward.clone();
        state.replay = false;
        state.pending.clear();
        // M-LOOP: `extended` is new; while it is off it appends no text, so fingerprints of worlds
        // that never use it stay byte-identical to the legacy ones (the M-CORE empty-mind rule).
        let debug = format!("|{state:?}");
        let debug = if state.extended || !state.need_since.is_empty() {
            debug
        } else {
            debug
                .replace(", extended: false", "")
                .replace(", need_since: {}", "")
        };
        text.push_str(&debug);
    }
    if engine.resources.rules.colony.is_some() {
        text.push_str(&format!(
            "|growth:{:?}|{:?}|{:?}|{:?}|{:?}",
            c.footfall, c.path_stage, c.footfall_touched, c.buildings, engine.resources.bed_of
        ));
    }
    if !engine.resources.content_state.is_empty() {
        text.push_str(&format!("|{:?}", engine.resources.content_state));
    }
    format!("{}-{:016x}", super::fingerprint(engine), fnv(&text))
}

/// The per-kind ledger at the end of a run (M2 goal 3.1), kinds with any item only.
fn items_json(engine: &SimEngine) -> Value {
    let mut out = serde_json::Map::new();
    for kind in ItemKind::all() {
        let t = invariants::ledger_of(&engine.world, &engine.resources, kind);
        if t.created == 0 {
            continue;
        }
        let l = &engine.resources.colony.item_ledger;
        out.insert(
            kind.name().to_string(),
            json!({
                "created": t.created, "ground": t.ground, "carried": t.carried, "held": t.held,
                "delivered": t.delivered, "shelved": t.shelved, "consumed": t.consumed,
                "crafted": l.crafted_of(kind), "burned": l.burned_of(kind),
            }),
        );
    }
    Value::Object(out)
}

/// Per-seed result of a colony run (goal 10.2 bars).
#[derive(Debug, Clone, Default)]
struct SeedRun {
    seed: u64,
    summary: Value,
    timing: Value,
    churn: Value,
    #[cfg(feature = "perf_arms")]
    arms: Value,
}

fn deaths(engine: &SimEngine) -> Value {
    let t = &engine.resources.tallies;
    json!({
        "starvation": t.deaths_starvation,
        "dehydration": t.deaths_dehydration,
        "exposure": t.deaths_exposure,
        "combat": t.deaths_combat,
        "old_age": t.deaths_old_age,
    })
}

/// The colony world of `seed` with the probe's `--story` choice applied (M5).
fn probe_world(seed: u64, story: &str, neighbours: &str) -> SimEngine {
    let mut engine = crate::scenes::colony_scene(seed);
    if let Some(rule) = engine.resources.rules.colony.as_mut() {
        if neighbours == "off" {
            rule.neighbours = None;
        }
        match story {
            "off" => rule.story = None,
            "no-beasts" => {
                if let Some(s) = rule.story.as_mut() {
                    s.beasts = false;
                }
            }
            _ => {}
        }
    }
    engine
}

const PLAY0_HEADER: &str = "day,alive,accepted,declined,stored_units,usable_units,daily_milli,food_days,short_in,reserve_days,reserve_need,reserve_missing,sick,warn_in,expected_units,hunger_x10,warn";

/// PLAY0a: one day's forecast row (the same forecast the player sees), for the seed-5 branch comparison.
/// FRAME1 F1: village growth per day (houses vs people), a separate file so the play0 CSV stays byte-identical.
const GROWTH_HEADER: &str =
    "day,alive,children,houses,households,sites_building,sites_complete,house_demand,era_order,era_state,era_progress,workshops,templates,fert_mult,fert_women,pregnant,fed_settlements";
fn growth_row(engine: &SimEngine, day: u64) -> String {
    use sim_core::colony::building_site::BuildingStatus;
    let b = &engine.resources.colony.buildings;
    let alive = engine.world.query::<&Agent>().iter().count();
    let children = engine
        .world
        .query::<(&Agent, &sim_core::components::Child)>()
        .iter()
        .count();
    let status = |s: BuildingStatus| b.sites.values().filter(|x| x.status == s).count();
    // v5 M1b: fertility view (life multiplier, partnered fertile women, pregnant, fed settlements).
    let (fert_mult, fert_women, pregnant, fed) =
        sim_systems::runtime::agent::fertility::diagnostics(&engine.world, &engine.resources);
    format!(
        "{day},{alive},{children},{},{},{},{},{},{},{},{},{},{},{fert_mult},{fert_women},{pregnant},{fed}\n",
        b.housing.houses.len(),
        b.housing.households.len(),
        status(BuildingStatus::Building),
        status(BuildingStatus::Complete),
        sim_systems::runtime::housing::housing_demand(&engine.world, &engine.resources),
        engine.resources.colony.tech.current_era.0,
        engine.resources.colony.tech.current_era.1,
        engine
            .resources
            .colony
            .tech
            .era_progress
            .iter()
            .map(u16::to_string)
            .collect::<Vec<_>>()
            .join("|"),
        // FRAME1 F5: standing workshop kinds (first day a kind appears = its completion day).
        engine
            .resources
            .colony
            .workshops
            .values()
            .map(|s| s.kind.name().to_string())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>()
            .join("|"),
        // FRAME1 F5: completed building templates with counts (era houses such as mud_brick_house show here).
        {
            // name:complete/all (sites still building show as complete < all).
            let mut t = std::collections::BTreeMap::<&str, (u32, u32)>::new();
            for s in b.sites.values() {
                let e = t.entry(s.template.as_str()).or_default();
                e.0 += u32::from(s.status == BuildingStatus::Complete);
                e.1 += 1;
            }
            t.iter()
                .map(|(k, (c, n))| format!("{k}:{c}/{n}"))
                .collect::<Vec<_>>()
                .join("|")
        }
    )
}

fn play0_row(engine: &SimEngine, day: u64) -> String {
    let res = &engine.resources;
    let alive = engine.world.query::<&Agent>().iter().count();
    let tallies = &res.colony.neighbours.tallies;
    let plan = sim_core::colony::steward::rules().ok().and_then(|data| {
        data.rules.iter().find_map(|rule| match &rule.action {
            sim_core::colony::steward::Action::FoodPlan(plan) => Some(plan.clone()),
            _ => None,
        })
    });
    let Some(plan) = plan else {
        return format!(
            "{day},{alive},{},{},,,,,,,,,,,,,\n",
            tallies.accepted, tallies.declined
        );
    };
    let facts = sim_systems::runtime::steward::food::summary(&engine.world, res, &plan);
    // Review fix Q1: mean hunger (tenths) so the scan can tell a real shortfall (hunger rising with
    // no food in reach) from a projected one.
    let (sum, n) = engine
        .world
        .query::<(&Agent, &sim_core::components::Hunger)>()
        .iter()
        .fold((0f64, 0u32), |(s, n), (_, (_, h))| {
            (s + f64::from(h.value), n + 1)
        });
    let hunger_x10 = if n == 0 {
        0
    } else {
        (sum * 10.0 / f64::from(n)).round() as i64
    };
    let f = sim_systems::runtime::steward::food::forecast::forecast(&engine.world, res, &plan);
    format!(
        "{day},{alive},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
        tallies.accepted,
        tallies.declined,
        facts.stored_units,
        facts.usable_units,
        facts.daily_milli,
        f.food_days,
        f.short_in.map_or(-1, i64::from),
        f.reserve_days,
        f.need_units,
        f.missing_units,
        f.sick,
        f.warn_in.map_or(-1, i64::from),
        f.expected_units,
        hunger_x10,
        u8::from(f.warn)
    )
}

fn run_seed(args: &ColonyArgs, script: &[ScriptEntry], seed: u64) -> Result<SeedRun, String> {
    let mut engine = probe_world(seed, &args.story, &args.neighbours);
    let mut mind_coverage = crate::mind_coverage::MindCoverage::default();
    let mut twin = args
        .check_determinism
        .then(|| probe_world(seed, &args.story, &args.neighbours));
    let mut b4 = args
        .b4
        .clone()
        .map(|config| super::b4::B4Watch::new(&engine, config, args.days * DAY))
        .transpose()?;
    let replay = script
        .iter()
        .any(|entry| entry.spec["source"].as_str() == Some("Steward"));
    for (index, e) in std::iter::once(&mut engine)
        .chain(twin.iter_mut())
        .enumerate()
    {
        e.resources.steward.replay = replay;
        if args.steward && !replay {
            let command = Command::SetSteward {
                on: true,
                scope: sim_core::colony::steward::StewardScope::All,
            };
            let before = if index == 0 {
                b4.as_ref().map(|watch| watch.before_command(e, &command))
            } else {
                None
            };
            let result = submit(e, command);
            if let (Some(watch), Some(before)) = (b4.as_mut(), before) {
                watch.after_command(e, before, &result);
            }
        }
        if let Some(on) = args.defence {
            if !replay {
                let result = submit(e, Command::SetStewardDefence { on });
                if !result.accepted {
                    return Err("defence setup command rejected".into());
                }
            }
        }
    }
    let total = args.days * DAY;
    let mut next = 0usize;
    let mut placed_tick: Option<u64> = None;
    let mut hut_done_tick: Option<u64> = None;
    let mut designated: Vec<(u32, u32)> = Vec::new();
    let mut designated_tick: Option<u64> = None;
    let mut felled_all_tick: Option<u64> = None;
    let mut loose_day5: Option<u64> = None;
    let mut logs_ground_by_day: Vec<u64> = Vec::with_capacity(args.days as usize);
    let mut cap_target_by_day: Vec<Value> = Vec::with_capacity(args.days as usize);
    let (mut ledger_bad, mut reserve_bad, mut first_bad) = (0u64, 0u64, Value::Null);
    let mut fingerprints = BTreeMap::new();
    let mut play0_rows: Vec<String> = Vec::new();
    let mut growth_rows: Vec<String> = Vec::new();
    let mut tick_ns: Vec<u64> = Vec::with_capacity(total as usize);
    let mut demography = super::demography::Demography::new(&engine);
    let mut economy = super::economy::Economy::new();
    let mut space = super::space::SpaceWatch::new();
    let mut knowledge = super::knowledge::KnowledgeWatch::new();
    let mut m5 = super::m5::M5Watch::new();
    let mut m55 = super::m55::M55Watch::new();
    let mut steward_watch = args.steward.then(super::steward::StewardWatch::default);
    let mut mux2_watch = args
        .mux2_policy
        .as_ref()
        .map(|_| super::mux2::Mux2Watch::default());
    let mut waiting: Vec<usize> = Vec::new();
    // `"every_days"` entries: (tick of the next application, entry), M3.
    let mut repeats: Vec<(u64, usize)> = Vec::new();
    #[cfg(feature = "perf_arms")]
    let mut arms = crate::arm_profile::ArmProfile::start();
    for tick in 0..total {
        let mut avoid = Vec::new();
        while next < script.len() && script[next].tick <= tick {
            waiting.push(next);
            next += 1;
        }
        repeats.retain(|&(at, i)| {
            if at <= tick {
                waiting.push(i);
                false
            } else {
                true
            }
        });
        let due: Vec<usize> = waiting
            .iter()
            .copied()
            .filter(|&i| entry_ready(&engine, &script[i].spec))
            .collect();
        waiting.retain(|i| !due.contains(i));
        for i in due {
            if let Some(days) = script[i].spec["every_days"].as_u64().filter(|d| *d > 0) {
                repeats.push((tick + days * DAY, i));
            }
            for cmd in resolve(&engine, &script[i].spec, &mut avoid)? {
                if matches!(cmd, Command::Steward { .. }) {
                    engine.resources.steward.pending.push((tick, cmd.clone()));
                    if let Some(t) = twin.as_mut() {
                        t.resources.steward.pending.push((tick, cmd));
                    }
                    continue;
                }
                let before = b4.as_ref().map(|watch| watch.before_command(&engine, &cmd));
                let result = submit(&mut engine, cmd.clone());
                if let (Some(watch), Some(before)) = (b4.as_mut(), before) {
                    watch.after_command(&engine, before, &result);
                }
                if let Some(t) = twin.as_mut() {
                    if submit(t, cmd.clone()) != result {
                        return Err(format!(
                            "DETERMINISM FAIL seed={seed} tick={tick} (command result)"
                        ));
                    }
                }
                if result.accepted {
                    match &cmd {
                        Command::PlaceBlueprint { .. } if placed_tick.is_none() => {
                            placed_tick = Some(tick)
                        }
                        Command::DesignateChopTiles { tiles } => {
                            designated.extend(tiles.iter().copied());
                            designated_tick.get_or_insert(tick);
                        }
                        Command::DesignateChop { .. } => {
                            designated = engine
                                .resources
                                .colony
                                .designations
                                .keys()
                                .copied()
                                .collect();
                            designated_tick.get_or_insert(tick);
                        }
                        _ => {}
                    }
                }
            }
        }
        if let Some(watch) = steward_watch.as_mut() {
            watch.before_tick(&engine);
        }
        if let Some(watch) = b4.as_mut() {
            watch.before_tick(&engine);
        }
        mind_coverage.before_tick(&engine.resources);
        let started = Instant::now();
        engine.tick();
        tick_ns.push(started.elapsed().as_nanos() as u64);
        mind_coverage.after_tick(&engine.resources);
        #[cfg(feature = "perf_arms")]
        arms.after_tick();
        demography.after_tick(&engine);
        economy.after_tick(&engine);
        space.after_tick(&engine);
        knowledge.after_tick(&engine);
        m5.after_tick(&engine);
        m55.after_tick(&engine);
        if let Some(watch) = steward_watch.as_mut() {
            watch.after_tick(&engine);
        }
        if let Some(watch) = mux2_watch.as_mut() {
            watch.after_tick(&engine);
        }
        if let Some(t) = twin.as_mut() {
            t.tick();
            #[cfg(feature = "perf_arms")]
            crate::arm_profile::ArmProfile::discard();
        }
        if let Err(problem) = invariants::check(&engine.world, &engine.resources) {
            if problem.contains("ledger") {
                ledger_bad += 1;
            } else {
                reserve_bad += 1;
            }
            if first_bad.is_null() {
                first_bad = json!({"tick": tick, "problem": problem});
            }
        }
        if let Some(watch) = b4.as_mut() {
            watch.conservation(ledger_bad, reserve_bad);
            watch.after_tick(&engine);
        }
        if hut_done_tick.is_none() && engine.resources.colony.tallies.huts_built > 0 {
            hut_done_tick = Some(tick);
        }
        if felled_all_tick.is_none()
            && !designated.is_empty()
            && designated
                .iter()
                .all(|t| !engine.resources.colony.trees.contains_key(t))
        {
            felled_all_tick = Some(tick);
        }
        let after = tick + 1;
        if let (Some(at), Some(path)) = (args.save_at, &args.save_out) {
            if after == at {
                let bytes = sim_systems::save::save(&mut engine)
                    .map_err(|e| format!("save at tick {at}: {e}"))?;
                std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
            }
        }
        if after == 5 * DAY {
            let c = &engine.resources.colony;
            loose_day5 = Some(
                c.ground_items
                    .iter()
                    .filter(|(t, s)| s.kind == ItemKind::Log && !c.zone_of_tile.contains_key(t))
                    .map(|(_, s)| u64::from(s.count))
                    .sum(),
            );
        }
        if after % 240 == 0 {
            let print = colony_fingerprint(&engine);
            if let Some(t) = &twin {
                if colony_fingerprint(t) != print {
                    return Err(format!("DETERMINISM FAIL seed={seed} tick={after}"));
                }
            }
            if after % DAY == 0 {
                fingerprints.insert(after / DAY, print);
                play0_rows.push(play0_row(&engine, after / DAY));
                growth_rows.push(growth_row(&engine, after / DAY));
                // LOOP-CAL-9: per-day log count (ground + in zones) and cap target.
                let c = &engine.resources.colony;
                let day_logs: u64 = c
                    .ground_items
                    .iter()
                    .filter(|(_, s)| s.kind == ItemKind::Log)
                    .map(|(_, s)| u64::from(s.count))
                    .sum();
                logs_ground_by_day.push(day_logs);
                let ct = sim_systems::runtime::steward::planning::wood_cap_target(
                    &engine.world,
                    &engine.resources,
                );
                cap_target_by_day.push(match ct {
                    Some((t, bn, ps)) => {
                        json!({"target": t, "building_need": bn, "pending_shelter": ps})
                    }
                    None => Value::Null,
                });
            }
        }
    }
    std::fs::write(
        args.out.join(format!("colony_s{seed}_play0.csv")),
        format!("{PLAY0_HEADER}\n{}", play0_rows.join("")),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(
        args.out.join(format!("colony_s{seed}_growth.csv")),
        format!("{GROWTH_HEADER}\n{}", growth_rows.join("")),
    )
    .map_err(|e| e.to_string())?;
    if let Some(dir) = &args.commands_out {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        std::fs::write(
            dir.join(format!("colony_s{seed}_commands.json")),
            serde_json::to_string_pretty(&log_json(&engine.resources.colony.command_log))
                .map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(dir) = &args.chronicle_out {
        let sha = std::env::var("WORLDSIM_GIT_SHA").unwrap_or_else(|_| "unknown".into());
        super::chronicle_out::write(dir, &engine, "colony", seed, &sha)?;
    }
    let c = &engine.resources.colony;
    let (created, ground, carried, delivered, consumed) =
        invariants::log_ledger(&engine.world, &engine.resources);
    let alive = engine.world.query::<&Agent>().iter().count();
    let within = |a: Option<u64>, b: Option<u64>, limit: u64| match (a, b) {
        (Some(a), Some(b)) => b.saturating_sub(a) <= limit,
        _ => false,
    };
    let mut summary = json!({
        "seed": seed,
        "days": args.days,
        "commands": c.command_log.len(),
        "commands_accepted": c.command_log.iter().filter(|r| r.result.accepted).count(),
        "hut_placed_tick": placed_tick,
        "hut_done_tick": hut_done_tick,
        "u1_hut_within_3_days": within(placed_tick, hut_done_tick, 3 * DAY),
        "trees_designated": designated.len(),
        "trees_designated_tick": designated_tick,
        "all_trees_felled_tick": felled_all_tick,
        "u2_trees_within_4_days": within(designated_tick, felled_all_tick, 4 * DAY),
        "loose_logs_day5": loose_day5,
        "u3_no_loose_logs_day5": loose_day5 == Some(0),
        "ledger_violation_ticks": ledger_bad,
        "reservation_violation_ticks": reserve_bad,
        "first_violation": first_bad,
        "stuck_cancels": c.tallies.cancels_of(sim_core::colony::CancelReason::Stuck),
        "cancels": c.tallies.cancels.iter().map(|(k, v)| (format!("{k:?}"), *v)).collect::<BTreeMap<_, _>>(),
        "jobs_taken": c.tallies.jobs_taken,
        "jobs_done": c.tallies.jobs_done,
        "trees_felled": c.tallies.trees_felled,
        "huts_built": c.tallies.huts_built,
        "founder_fixes": c.tallies.founder_fixes,
        "camp_pass_tiles": c.tallies.camp_pass_tiles,
        "logs": {"created": created, "ground": ground, "carried": carried, "delivered": delivered, "consumed": consumed},
        "items": items_json(&engine),
        "quarry_batches": c.tallies.quarry_batches,
        "workshops_built": c.tallies.workshops_built,
        "crafts_done": c.tallies.crafts_done,
        "crafts_lost": c.tallies.crafts_lost,
        "chops_with_axe": c.tallies.chops_with_axe,
        "axes_worn_out": c.tallies.axes_worn_out,
        "nodes_exhausted": c.tallies.nodes_exhausted,
        "nodes_left": c.nodes.len(),
        "deaths": deaths(&engine),
        "births": engine.resources.tallies.births,
        "alive_end": alive,
        "demography": demography.report(&engine),
        "fingerprints": fingerprints,
        "m2": economy.report(&engine),
        "m3": space.report(&engine),
    });
    if mind_coverage.active() {
        summary["mind_coverage"] = mind_coverage.report();
    }
    summary["m4"] = knowledge.report(&engine);
    summary["m5"] = m5.report(&engine);
    summary["m55"] = m55.report(&engine);
    summary["logs_ground_by_day"] = json!(logs_ground_by_day);
    summary["cap_target_by_day"] = json!(cap_target_by_day);
    if let Some(watch) = b4 {
        summary["b4"] = serde_json::to_value(watch.report(&engine))
            .map_err(|e| format!("B4 serialization: {e}"))?;
    }
    if let Some(watch) = mux2_watch {
        let mut measured = watch.report(&engine);
        measured["inputs"] = json!({"steward":args.steward,"defence":args.defence,
            "story":args.story,"neighbours":args.neighbours,"player_script":args.commands.is_some(),
            "policy_sha256":args.mux2_policy,"source_sha":std::env::var("WORLDSIM_GIT_SHA").unwrap_or_else(|_| "unknown".into()),
            "defence_enabled_end":engine.resources.steward.defence.enabled});
        summary["mux2"] = measured;
    }
    if let Some(watch) = steward_watch {
        summary["mux"] = watch.report(&engine);
    }
    let mut sorted = tick_ns.clone();
    sorted.sort_unstable();
    let mean = tick_ns.iter().sum::<u64>() as f64 / tick_ns.len().max(1) as f64 / 1e6;
    let p99 = sorted.get(sorted.len() * 99 / 100).copied().unwrap_or(0) as f64 / 1e6;
    Ok(SeedRun {
        seed,
        summary,
        timing: json!({"seed": seed, "mean_ms": mean, "p99_ms": p99, "ticks": tick_ns.len()}),
        churn: json!({"seed": seed, "churn": super::churn::report(&engine)}),
        #[cfg(feature = "perf_arms")]
        arms: arms.report().map_err(|e| format!("arm profile: {e}"))?,
    })
}

/// Run every seed (a scoped pool of `workers`) and write the outputs.
pub fn run(args: &ColonyArgs) -> Result<(), String> {
    let script = match &args.commands {
        Some(path) => load_script(path)?,
        None => Vec::new(),
    };
    std::fs::create_dir_all(&args.out).map_err(|e| e.to_string())?;
    let seeds: Vec<u64> = args.seeds.clone().collect();
    let mut runs: Vec<SeedRun> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..args.workers)
            .map(|w| {
                let seeds = &seeds;
                let script = &script;
                scope.spawn(move || {
                    seeds
                        .iter()
                        .skip(w)
                        .step_by(args.workers)
                        .map(|&s| run_seed(args, script, s))
                        .collect::<Result<Vec<_>, String>>()
                })
            })
            .collect();
        let mut all = Vec::new();
        for h in handles {
            all.extend(
                h.join()
                    .map_err(|_| "colony probe worker panicked".to_string())??,
            );
        }
        Ok::<_, String>(all)
    })?;
    runs.sort_by_key(|r| r.seed);
    #[cfg(feature = "perf_arms")]
    std::fs::write(
        args.out.join("perf_arms.json"),
        serde_json::to_vec_pretty(&json!({
            "scene": "colony", "days": args.days,
            "inputs": {
                "steward": args.steward, "defence": args.defence,
                "story": args.story, "neighbours": args.neighbours,
                "commands": args.commands.as_ref().and_then(|path| path.file_name()).and_then(|name| name.to_str()),
                "check_determinism": args.check_determinism
            },
            "seeds": runs.iter().map(|r| json!({"seed":r.seed,"profile":r.arms})).collect::<Vec<_>>()
        })).map_err(|e| e.to_string())?,
    ).map_err(|e| e.to_string())?;
    let summary = json!({
        "scene": "colony",
        "days": args.days,
        "seeds": runs.iter().map(|r| r.summary.clone()).collect::<Vec<_>>(),
    });
    std::fs::write(
        args.out.join("summary.json"),
        serde_json::to_string_pretty(&summary).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let timing = json!({
        "script": args.commands.as_ref().map(|p| p.display().to_string()),
        "seeds": runs.iter().map(|r| r.timing.clone()).collect::<Vec<_>>(),
    });
    std::fs::write(
        args.out.join("timing.json"),
        serde_json::to_string_pretty(&timing).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(
        args.out.join("churn.json"),
        serde_json::to_string_pretty(&json!({
            "seeds": runs.iter().map(|r| r.churn.clone()).collect::<Vec<_>>(),
        }))
        .map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    if args.check_determinism {
        println!("DETERMINISM PASS");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colony_args_parse_and_reject() {
        let a = ColonyArgs::parse(
            [
                "--scene",
                "colony",
                "--seeds",
                "2..4",
                "--days",
                "3",
                "--commands",
                "x.json",
                "--check-determinism",
            ]
            .map(String::from),
        )
        .expect("valid");
        assert_eq!((a.seeds, a.days, a.check_determinism), (2..4, 3, true));
        assert!(ColonyArgs::parse(["--seeds", "4..4"].map(String::from)).is_err());
        assert!(ColonyArgs::parse(["--bogus", "1"].map(String::from)).is_err());
        let save = ColonyArgs::parse(
            [
                "--seeds",
                "5..6",
                "--save-at",
                "100",
                "--save-out",
                "w.save",
            ]
            .map(String::from),
        )
        .expect("valid save");
        assert_eq!(save.save_at, Some(100));
        for bad in [
            &[
                "--seeds",
                "5..7",
                "--save-at",
                "100",
                "--save-out",
                "w.save",
            ][..],
            &["--seeds", "5..6", "--save-at", "100"],
            &["--seeds", "5..6", "--save-out", "w.save"],
            &[
                "--seeds",
                "5..6",
                "--days",
                "1",
                "--save-at",
                "1441",
                "--save-out",
                "w",
            ],
        ] {
            assert!(ColonyArgs::parse(bad.iter().map(|s| (*s).to_string())).is_err());
        }
    }

    #[test]
    fn ring_order_is_chebyshev_rings_in_y_x_order() {
        let first: Vec<_> = ring_order((5, 5), 1).collect();
        assert_eq!(first[0], (5, 5));
        assert_eq!(&first[1..4], &[(4, 4), (5, 4), (6, 4)]);
        assert_eq!(first.len(), 9);
    }

    #[test]
    fn a_recorded_command_log_replays_to_a_byte_identical_summary() {
        let base = std::env::temp_dir().join(format!("m1_colony_replay_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let script = base.join("script.json");
        std::fs::create_dir_all(&base).expect("tmp");
        std::fs::write(
            &script,
            r#"[{"tick": 360, "cmd": "designate_chop_tiles", "resolve": "nearest_trees", "count": 15},
                {"tick": 360, "cmd": "add_stockpile", "resolve": "stockpile_east", "size": 4, "offset": 3},
                {"tick": 360, "cmd": "place_blueprint", "kind": "hut", "resolve": "south_of_hearth"}]"#,
        )
        .expect("script");
        let first = ColonyArgs {
            seeds: 5..6,
            days: 2,
            workers: 1,
            out: base.join("first"),
            commands: Some(script),
            commands_out: Some(base.join("log")),
            check_determinism: false,
            chronicle_out: None,
            save_at: None,
            save_out: None,
            story: "on".into(),
            neighbours: "on".into(),
            steward: false,
            defence: None,
            mux2_policy: None,
            b4: None,
        };
        run(&first).expect("scripted run");
        let replay = ColonyArgs {
            out: base.join("replay"),
            commands: Some(base.join("log").join("colony_s5_commands.json")),
            commands_out: Some(base.join("log2")),
            ..first.clone()
        };
        run(&replay).expect("replay");
        let a = std::fs::read(base.join("first/summary.json")).expect("a");
        let b = std::fs::read(base.join("replay/summary.json")).expect("b");
        assert_eq!(a, b, "summaries differ");
        let summary: Value = serde_json::from_slice(&a).expect("json");
        assert_eq!(summary["seeds"][0]["commands_accepted"], json!(3));
        assert!(summary["seeds"][0]["jobs_taken"].as_u64().unwrap_or(0) > 0);
        assert_eq!(
            std::fs::read(base.join("log/colony_s5_commands.json")).expect("log"),
            std::fs::read(base.join("log2/colony_s5_commands.json")).expect("log2"),
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_play0_policy_log_replays_to_a_byte_identical_summary_and_play0_csv() {
        let base = std::env::temp_dir().join(format!("play0_replay_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let script = base.join("script.json");
        std::fs::create_dir_all(&base).expect("tmp");
        std::fs::write(
            &script,
            r#"[{"tick": 60, "cmd": "set_reserve_policy", "days": 20},
                {"tick": 60, "cmd": "set_migrant_policy", "policy": "always"},
                {"tick": 1500, "cmd": "set_domain_priority", "domain": "food", "level": 1}]"#,
        )
        .expect("script");
        let first = ColonyArgs {
            seeds: 5..6,
            days: 2,
            workers: 1,
            out: base.join("first"),
            commands: Some(script),
            commands_out: Some(base.join("log")),
            check_determinism: false,
            chronicle_out: None,
            save_at: None,
            save_out: None,
            story: "on".into(),
            neighbours: "on".into(),
            steward: true,
            defence: None,
            mux2_policy: None,
            b4: None,
        };
        run(&first).expect("scripted run");
        let replay = ColonyArgs {
            out: base.join("replay"),
            commands: Some(base.join("log").join("colony_s5_commands.json")),
            commands_out: Some(base.join("log2")),
            ..first.clone()
        };
        run(&replay).expect("replay");
        for name in ["summary.json", "colony_s5_play0.csv"] {
            assert_eq!(
                std::fs::read(base.join("first").join(name)).expect("a"),
                std::fs::read(base.join("replay").join(name)).expect("b"),
                "{name} differs"
            );
        }
        let log = std::fs::read_to_string(base.join("log/colony_s5_commands.json")).expect("log");
        for name in [
            "set_reserve_policy",
            "set_migrant_policy",
            "set_domain_priority",
        ] {
            assert!(log.contains(name), "{name} logged");
        }
        let csv = std::fs::read_to_string(base.join("first/colony_s5_play0.csv")).expect("csv");
        assert!(
            csv.lines()
                .nth(1)
                .is_some_and(|row| row.split(',').nth(9) == Some("20")),
            "{csv}"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn an_m2_command_log_with_bills_and_priorities_replays_identically() {
        let base = std::env::temp_dir().join(format!("m2_colony_replay_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let script =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tools/v8/m2_u_script.json");
        let first = ColonyArgs {
            seeds: 2..3,
            days: 3,
            workers: 1,
            out: base.join("first"),
            commands: Some(script),
            commands_out: Some(base.join("log")),
            check_determinism: false,
            chronicle_out: None,
            save_at: None,
            save_out: None,
            story: "on".into(),
            neighbours: "on".into(),
            steward: false,
            defence: None,
            mux2_policy: None,
            b4: None,
        };
        run(&first).expect("scripted run");
        let replay = ColonyArgs {
            out: base.join("replay"),
            commands: Some(base.join("log").join("colony_s2_commands.json")),
            commands_out: Some(base.join("log2")),
            ..first.clone()
        };
        run(&replay).expect("replay");
        let a = std::fs::read(base.join("first/summary.json")).expect("a");
        let b = std::fs::read(base.join("replay/summary.json")).expect("b");
        assert_eq!(a, b, "summaries differ");
        let log: Value = serde_json::from_slice(
            &std::fs::read(base.join("log/colony_s2_commands.json")).expect("log"),
        )
        .expect("json");
        let names: Vec<&str> = log
            .as_array()
            .map(|l| l.iter().filter_map(|e| e["cmd"].as_str()).collect())
            .unwrap_or_default();
        // Both priorities, the quarry marks and all three bills (applied once the workshops stood).
        for name in ["set_work_priority", "designate_quarry", "place_blueprint"] {
            assert!(names.contains(&name), "{name} missing from {names:?}");
        }
        assert_eq!(
            names.iter().filter(|n| **n == "add_bill").count(),
            3,
            "{names:?}"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn physical_food_commands_round_trip_with_player_and_steward_provenance() {
        let engine = crate::scenes::colony_scene(0);
        for command in [
            Command::DesignateHarvest {
                x0: 2,
                y0: 3,
                x1: 5,
                y1: 7,
            },
            Command::DeployFoodPot { tile: (11, 13) },
        ] {
            for cmd in [
                command.clone(),
                Command::Steward {
                    rule: 8,
                    command: Box::new(command),
                },
            ] {
                let json = command_json(360, &cmd);
                assert_eq!(
                    resolve(&engine, &json, &mut Vec::new()).expect("food command"),
                    vec![cmd]
                );
            }
        }
        for malformed in [
            json!({"cmd": "designate_harvest", "x0": 2, "y0": 3, "x1": 5}),
            json!({"cmd": "deploy_food_pot", "x": 11}),
        ] {
            assert!(resolve(&engine, &malformed, &mut Vec::new()).is_err());
        }
    }

    #[test]
    fn building_commands_round_trip_with_player_and_steward_provenance() {
        let engine = crate::scenes::colony_scene(0);
        let mut commands = vec![
            Command::UpgradeBuilding { site: u32::MAX },
            Command::AddHousingZone {
                x0: 2,
                y0: 3,
                x1: 11,
                y1: 17,
            },
        ];
        for station in [None, Some("wood_bench".to_owned()), Some(String::new())] {
            commands.push(Command::BuildTemplate {
                id: "workshop_shed".to_owned(),
                anchor: (19, 23),
                rotation: 3,
                station,
            });
        }
        for command in commands {
            for cmd in [
                command.clone(),
                Command::Steward {
                    rule: 8,
                    command: Box::new(command),
                },
            ] {
                let json = command_json(360, &cmd);
                assert_eq!(json["tick"], 360);
                assert_eq!(
                    resolve(&engine, &json, &mut Vec::new()).expect("building command"),
                    vec![cmd]
                );
            }
        }
        let without_station = json!({
            "cmd": "build_template", "id": "log_house", "x": 19, "y": 23, "rotation": 0
        });
        assert_eq!(
            resolve(&engine, &without_station, &mut Vec::new()).unwrap(),
            vec![Command::BuildTemplate {
                id: "log_house".to_owned(),
                anchor: (19, 23),
                rotation: 0,
                station: None,
            }]
        );
        for malformed in [
            json!({"cmd": "build_template", "x": 19, "y": 23, "rotation": 0}),
            json!({"cmd": "build_template", "id": "log_house", "x": 19, "rotation": 0}),
            json!({"cmd": "build_template", "id": "log_house", "x": 19, "y": 23}),
            json!({"cmd": "build_template", "id": "log_house", "x": 19, "y": 23, "rotation": 256}),
            json!({"cmd": "build_template", "id": "log_house", "x": 19, "y": 23, "rotation": 0, "station": 2}),
            json!({"cmd": "upgrade_building"}),
            json!({"cmd": "add_housing_zone", "x0": 2, "y0": 3, "x1": 11}),
        ] {
            assert!(resolve(&engine, &malformed, &mut Vec::new()).is_err());
        }
    }

    #[test]
    fn farming_commands_round_trip_without_losing_modes_or_crop() {
        use sim_core::colony::cultivation::FieldWork;
        let engine = crate::scenes::colony_scene(0);
        let crop = sim_core::colony::content::installed_or_bundled()
            .crop_by_name("emmer")
            .expect("bundled crop");
        let mut commands = vec![
            Command::ZoneField {
                min: (2, 3),
                max: (4, 5),
                crop,
            },
            Command::EraseField {
                min: (2, 3),
                max: (4, 5),
            },
        ];
        commands.extend(
            [FieldWork::Auto, FieldWork::Now, FieldWork::Paused]
                .into_iter()
                .map(|mode| Command::SetFieldWork { tile: (2, 3), mode }),
        );
        for command in commands {
            assert_eq!(
                resolve(&engine, &command_json(360, &command), &mut Vec::new())
                    .expect("field script"),
                vec![command]
            );
        }
        assert!(resolve(
            &engine,
            &json!({"cmd":"set_field_work","x":2,"y":3,"mode":"instant"}),
            &mut Vec::new()
        )
        .is_err());
    }

    #[test]
    fn command_json_round_trips_through_resolve() {
        let engine = crate::scenes::colony_scene(0);
        for cmd in u_script_commands(&engine) {
            let back =
                resolve(&engine, &command_json(360, &cmd), &mut Vec::new()).expect("concrete");
            assert_eq!(back, vec![cmd]);
        }
    }
}

#[cfg(test)]
mod mux2_args_tests {
    use super::*;
    fn args(extra: &[&str]) -> Result<ColonyArgs, String> {
        let mut values: Vec<String> = [
            "--scene",
            "colony",
            "--steward",
            "on",
            "--days",
            "48",
            "--mux2-observe",
            "--mux2-policy-sha256",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        values.push("a".repeat(64));
        values.extend(extra.iter().map(|s| (*s).to_owned()));
        ColonyArgs::parse(values)
    }
    #[test]
    fn evaluation_requires_explicit_arm_and_equivalent_inputs() {
        for arm in ["on", "off"] {
            assert!(args(&["--defence", arm]).is_ok());
        }
        assert!(args(&[]).is_err());
        for bad in [
            ["--commands", "player.json"],
            ["--story", "no-beasts"],
            ["--neighbours", "off"],
            ["--steward", "off"],
            ["--days", "47"],
        ] {
            assert!(args(&["--defence", "on", bad[0], bad[1]]).is_err());
        }
        let old = ColonyArgs::parse(Vec::<String>::new()).expect("legacy defaults");
        assert!(old.defence.is_none() && old.mux2_policy.is_none());
    }
}
