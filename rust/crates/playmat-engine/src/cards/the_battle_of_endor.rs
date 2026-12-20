//! The Battle of Endor: "Create X 1/1 green Ewok creature tokens. Put X +1/+1 counters on each creature you control.
//! Creatures you control gain trample and haste until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheBattleOfEndor.TheBattleOfEndorEffect", apply)];

/// Puts X +1/+1 counters on each creature the controller currently controls.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let x = cx.item.x;
    if x <= 0 {
        return Some(());
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == you && game.has_type(p, CardType::Creature))
        .collect();
    for p in creatures {
        put_counters(game, p, "+1/+1", x, you);
    }
    Some(())
}
