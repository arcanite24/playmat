//! Greater Werewolf: "At end of combat, put a -0/-2 counter on each creature blocking or blocked by Greater Werewolf."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GreaterWerewolf.GreaterWerewolfEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let blocking_snapshot = game.obj(src).blocking.clone();
    let blocked_by_snapshot = game.obj(src).blocked_by.clone();
    let targets: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            game.has_type(id, CardType::Creature)
                && (game.obj(id).blocking.contains(&src)
                    || game.obj(id).blocked_by.contains(&src)
                    || blocking_snapshot.contains(&id)
                    || blocked_by_snapshot.contains(&id))
        })
        .collect();
    for id in targets {
        if game.obj(id).zone == Zone::Battlefield {
            add_counters_by(game, id, "-0/-2", 1, Some(you));
        }
    }
    Some(())
}
