//! Wolverine, Best There Is:
//! - "Double all damage Wolverine would deal."
//! - "At the beginning of each end step, if Wolverine dealt damage to another creature this turn, put a +1/+1 counter
//!   on him."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::replacement(
        "WolverineBestThereIs.WolverineBestThereIsEffect",
        &[EventType::DamagePlayer, EventType::DamagePermanent],
        applies,
        replace,
    ),
    Handler::condition("WolverineBestThereIs.WolverineBestThereIsCondition", dealt_damage_to_other_creature),
];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    matches!(ev.kind, EventType::DamagePlayer | EventType::DamagePermanent) && ev.source == Some(cx.source)
}

fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_mul(2);
    false
}

fn dealt_damage_to_other_creature(game: &Game, _you: Seat, source: ObjId) -> bool {
    let src_zcc = game.obj(source).zcc;
    game.watch.damage.iter().any(|d| {
        if d.source != source || d.source_zcc != src_zcc {
            return false;
        }
        let Target::Obj(target) = d.to else {
            return false;
        };
        target != source && game.has_type(target, CardType::Creature)
    })
}
