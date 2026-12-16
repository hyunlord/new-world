//! M1a smoke / first-divergence driver: the colony scene (no commands) for each
//! seed, with the per-phase state hash recorder (`sim_test::phase_hash`).
//!
//! `phase_hash --seeds 0..3 --days 60 --out DIR [--every N] [--from T] [--to T]
//! [--detail] [--dump TICK:INDEX]` writes `DIR/seed<N>.txt` (hash lines) and
//! prints `END seed=<N> tick=<T> digest=<hex>` per seed; the physical ledger and
//! job invariants are checked once per day (a failure exits 1).
use std::path::PathBuf;
use std::process::ExitCode;

use sim_test::phase_hash::{state_digest, Config, Recorder};

struct Args {
    seeds: std::ops::Range<u64>,
    days: u64,
    out: PathBuf,
    every: u64,
    from: u64,
    to: u64,
    detail: bool,
    dump: Option<(u64, usize)>,
}

fn parse() -> Result<Args, String> {
    let mut args = Args {
        seeds: 0..1,
        days: 1,
        out: PathBuf::from("."),
        every: 1,
        from: 0,
        to: u64::MAX,
        detail: false,
        dump: None,
    };
    let mut it = std::env::args().skip(1);
    let num = |v: Option<String>, key: &str| -> Result<u64, String> {
        v.ok_or(format!("{key} needs a value"))?
            .parse()
            .map_err(|e| format!("{key}: {e}"))
    };
    while let Some(key) = it.next() {
        match key.as_str() {
            "--seeds" => {
                let v = it.next().ok_or("--seeds needs a..b")?;
                let (a, b) = v.split_once("..").ok_or("--seeds needs a..b")?;
                args.seeds =
                    a.parse().map_err(|_| "bad seed")?..b.parse().map_err(|_| "bad seed")?;
            }
            "--seed" => {
                let s = num(it.next(), "--seed")?;
                args.seeds = s..s + 1;
            }
            "--days" => args.days = num(it.next(), "--days")?,
            "--out" => args.out = PathBuf::from(it.next().ok_or("--out needs a dir")?),
            "--every" => args.every = num(it.next(), "--every")?.max(1),
            "--from" => args.from = num(it.next(), "--from")?,
            "--to" => args.to = num(it.next(), "--to")?,
            "--detail" => args.detail = true,
            "--dump" => {
                let v = it.next().ok_or("--dump needs TICK:INDEX")?;
                let (t, i) = v.split_once(':').ok_or("--dump needs TICK:INDEX")?;
                args.dump = Some((
                    t.parse().map_err(|_| "bad tick")?,
                    i.parse().map_err(|_| "bad index")?,
                ));
            }
            other => return Err(format!("unknown argument {other}")),
        }
    }
    Ok(args)
}

fn run(seed: u64, args: &Args) -> Result<String, String> {
    let mut engine = sim_test::scenes::colony_scene(seed);
    let config = Config {
        out: args.out.join(format!("seed{seed}.txt")),
        every: args.every,
        from: args.from,
        to: args.to,
        detail: args.detail,
        dump: args.dump,
    };
    let recorder = Recorder::new(config).map_err(|e| e.to_string())?;
    engine.set_phase_observer(Some(Box::new(recorder)));
    let per_day = engine.resources.ticks_per_day.max(1);
    let end = args.days.saturating_mul(per_day);
    while engine.current_tick() < end {
        engine.tick();
        if engine.current_tick().is_multiple_of(per_day) {
            sim_systems::runtime::jobs::invariants::check(&engine.world, &engine.resources)
                .map_err(|e| {
                    format!(
                        "seed {seed} tick {}: invariants: {e}",
                        engine.current_tick()
                    )
                })?;
        }
    }
    drop(engine.take_phase_observer());
    let digest = state_digest(&engine)?;
    Ok(format!(
        "END seed={seed} tick={} digest={digest:016x}",
        engine.current_tick()
    ))
}

fn main() -> ExitCode {
    let args = match parse() {
        Ok(args) => args,
        Err(error) => {
            eprintln!("phase_hash: {error}");
            return ExitCode::from(2);
        }
    };
    if let Err(error) = std::fs::create_dir_all(&args.out) {
        eprintln!("phase_hash: {error}");
        return ExitCode::from(2);
    }
    let results: Vec<Result<String, String>> = std::thread::scope(|scope| {
        let handles: Vec<_> = args
            .seeds
            .clone()
            .map(|seed| {
                let args = &args;
                scope.spawn(move || run(seed, args))
            })
            .collect();
        handles
            .into_iter()
            .map(|h| {
                h.join()
                    .unwrap_or_else(|_| Err("seed thread panicked".into()))
            })
            .collect()
    });
    let mut ok = true;
    for result in results {
        match result {
            Ok(line) => println!("{line}"),
            Err(error) => {
                ok = false;
                println!("FAIL {error}");
            }
        }
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}
