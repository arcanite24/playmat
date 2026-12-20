//! Ib Halfheart, Goblin Tactician: "Whenever another Goblin you control becomes blocked, sacrifice it. If you do, it
//! deals 4 damage to each creature blocking it."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("IbHalfheartGoblinTactician.IbHalfheartGoblinTacticianEffect", apply)];

/// Sacrifices the blocked Goblin; if it leaves the battlefield, it deals 4 damage to each creature that was blocking
/// it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(blocked) = cx.obj(0) else { return Some(()) };
    if game.obj(blocked).zone != Zone::Battlefield {
        return Some(());
    }
    let blockers: Vec<ObjId> = game.obj(blocked).blocked_by.clone();
    sacrifice(game, blocked);
    if game.obj(blocked).zone == Zone::Battlefield {
        return Some(());
    }
    for blocker in blockers {
        if game.obj(blocker).zone == Zone::Battlefield {
            deal_damage(game, blocked, Target::Obj(blocker), 4, false);
        }
    }
    Some(())
}
