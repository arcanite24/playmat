//! Defiant Vanguard: "When Defiant Vanguard blocks, at end of combat, destroy it and all creatures it blocked this
//! turn. {5}, {T}: Search your library for a Rebel permanent card with mana value 4 or less, put it onto the
//! battlefield, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "DefiantVanguard.DefiantVanguardTriggeredAbility",
        "new BlocksSourceTriggeredAbility($0, false)",
        any_batch,
    ),
    Handler::effect("DefiantVanguard.DefiantVanguardEffect", apply),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let vanguard = cx.source;
    let mut to_destroy: Vec<ObjId> = Vec::new();
    for &(blocker, attacker) in &game.watch.blocks {
        if blocker == vanguard {
            let ao = game.obj(attacker.0);
            if ao.zone == Zone::Battlefield && ao.zcc == attacker.1 {
                to_destroy.push(attacker.0);
            }
        }
    }
    if cx.source_on_battlefield(game) {
        to_destroy.push(vanguard.0);
    }
    to_destroy.sort();
    to_destroy.dedup();
    for id in to_destroy {
        destroy(game, id);
    }
    Some(())
}
