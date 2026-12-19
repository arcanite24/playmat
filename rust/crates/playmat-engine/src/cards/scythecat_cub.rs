//! Scythecat Cub: "Trample. Landfall -- Whenever a land you control enters, put a +1/+1 counter on target creature
//! you control. If this is the second time this ability has resolved this turn, double the number of +1/+1 counters
//! on that creature instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ScythecatCub.ScythecatCubEffect", apply)];

/// Puts one +1/+1 counter on the target creature, or doubles its +1/+1 counters if this is the second resolution of
/// this ability this turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let count = if let Some((index, _)) = cx.item.ability {
        let src = cx.source_id();
        let (turn, zcc) = (game.turn, game.obj(src).zcc);
        let times = game
            .abilities_resolved
            .iter()
            .filter(|r| r.0 == src && r.1 == index && r.2 == zcc && r.3 == turn)
            .count();
        if times == 2 {
            game.obj(target).counter("+1/+1")
        } else {
            1
        }
    } else {
        1
    };
    if count > 0 {
        add_counters_by(game, target, "+1/+1", count, Some(cx.controller()));
    }
    Some(())
}
