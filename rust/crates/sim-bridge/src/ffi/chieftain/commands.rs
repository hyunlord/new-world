//! Validate UI integer/string transport before forwarding existing replayable commands.
use sim_core::colony::chieftain::ReturnCondition;
use sim_core::colony::{Command, CommandResult, ItemKind, RejectReason};
use sim_engine::SimEngine;

/// Change player-led mode through the ordinary command log.
pub fn submit_mode(engine: &mut SimEngine, enabled: bool) -> CommandResult {
    sim_systems::commands::submit(engine, Command::SetChieftainMode { enabled })
}

/// Set the existing continuous food target; never wrap UI integers into small fields.
pub fn submit_food(engine: &mut SimEngine, days: i64, min_workers: i64) -> CommandResult {
    let (Ok(days), Ok(min_workers)) = (u8::try_from(days), u8::try_from(min_workers)) else {
        return CommandResult::rejected(RejectReason::Unknown);
    };
    sim_systems::commands::submit(engine, Command::OrderFoodStock { days, min_workers })
}

/// Submit an existing template with priority/worker ownership through the normal log.
pub fn submit_build(
    engine: &mut SimEngine,
    id: &str,
    anchor: (i32, i32),
    rotation: i64,
    station: &str,
    priority: i64,
    max_workers: i64,
) -> CommandResult {
    let (Ok(x), Ok(y)) = (u32::try_from(anchor.0), u32::try_from(anchor.1)) else {
        return CommandResult::rejected(RejectReason::OutOfMap);
    };
    let (Ok(rotation), Ok(priority), Ok(max_workers)) = (
        u8::try_from(rotation),
        u8::try_from(priority),
        u8::try_from(max_workers),
    ) else {
        return CommandResult::rejected(RejectReason::Unknown);
    };
    sim_systems::commands::submit(
        engine,
        Command::OrderBuild {
            id: id.to_owned(),
            anchor: (x, y),
            rotation,
            station: (!station.is_empty()).then(|| station.to_owned()),
            priority,
            max_workers,
        },
    )
}

/// Named-resource expedition; zero stock target means return at the deadline.
pub fn submit_zone(
    engine: &mut SimEngine,
    resource: &str,
    rect: (i32, i32, i32, i32),
    workers: i64,
    days: i64,
    stock_target: i64,
) -> CommandResult {
    let Some(resource) = ItemKind::from_name(resource) else {
        return CommandResult::rejected(RejectReason::Unknown);
    };
    let (Ok(x0), Ok(y0), Ok(x1), Ok(y1)) = (
        u32::try_from(rect.0),
        u32::try_from(rect.1),
        u32::try_from(rect.2),
        u32::try_from(rect.3),
    ) else {
        return CommandResult::rejected(RejectReason::OutOfMap);
    };
    let (Ok(workers), Ok(days), Ok(stock_target)) = (
        u8::try_from(workers),
        u8::try_from(days),
        u32::try_from(stock_target),
    ) else {
        return CommandResult::rejected(RejectReason::Unknown);
    };
    let return_when = if stock_target == 0 {
        ReturnCondition::DaysElapsed
    } else {
        ReturnCondition::StockReached(stock_target)
    };
    sim_systems::commands::submit(
        engine,
        Command::OrderWorkZone {
            resource,
            min: (x0, y0),
            max: (x1, y1),
            workers,
            days,
            return_when,
        },
    )
}

/// Request real rest through the replay log; negative bridge identities never wrap.
pub fn submit_rest(engine: &mut SimEngine, order: i64, agent: i64) -> CommandResult {
    let (Ok(order), Ok(agent)) = (u64::try_from(order), u64::try_from(agent)) else {
        return CommandResult::rejected(RejectReason::Unknown);
    };
    sim_systems::commands::submit(engine, Command::OrderRestFirst { order, agent })
}

/// Grant a physical extra meal through the replay log; invalid identities never wrap.
pub fn submit_ration(engine: &mut SimEngine, order: i64, agent: i64) -> CommandResult {
    let (Ok(order), Ok(agent)) = (u64::try_from(order), u64::try_from(agent)) else {
        return CommandResult::rejected(RejectReason::Unknown);
    };
    sim_systems::commands::submit(engine, Command::OrderExtraRation { order, agent })
}

/// Assign two real armed escorts through the replay log.
pub fn submit_escorts(engine: &mut SimEngine, order: i64, agent: i64) -> CommandResult {
    let (Ok(order), Ok(agent)) = (u64::try_from(order), u64::try_from(agent)) else {
        return CommandResult::rejected(RejectReason::Unknown);
    };
    sim_systems::commands::submit(engine, Command::OrderEscorts { order, agent })
}

/// Request the exact previewed replacement through the replay log.
pub fn submit_reassign(
    engine: &mut SimEngine,
    order: i64,
    agent: i64,
    replacement: i64,
) -> CommandResult {
    let (Ok(order), Ok(agent), Ok(replacement)) = (
        u64::try_from(order),
        u64::try_from(agent),
        u64::try_from(replacement),
    ) else {
        return CommandResult::rejected(RejectReason::Unknown);
    };
    sim_systems::commands::submit(
        engine,
        Command::OrderReassign {
            order,
            agent,
            replacement,
        },
    )
}
