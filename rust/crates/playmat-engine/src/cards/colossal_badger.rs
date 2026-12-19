//! Colossal Badger // Dig Deep: "Choose target creature. Mill four cards, then put a +1/+1 counter on that creature
//! for each creature card milled this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ColossalBadger.ColossalBadgerEffect", apply)];

/// Mills four cards, then puts a +1/+1 counter on the target creature for each creature card milled.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top: Vec<ObjId> = game.player(you).library.iter().take(4).copied().collect();
    note(game, EventKind::Milled, Some(you), None, None, top.len() as i32);
    let mut creatures = 0;
    for c in top {
        game.move_to(c, Zone::Graveyard);
        if game.obj(c).is(CardType::Creature) {
            creatures += 1;
        }
    }
    if creatures > 0 {
        let Some(target) = cx.obj(0) else {
            return Some(());
        };
        if game.obj(target).zone == Zone::Battlefield {
            put_counters(game, target, "+1/+1", creatures, you);
        }
    }
    Some(())
}
