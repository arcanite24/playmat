//! Reckless Endeavor: "Roll two d12 and choose one result. Reckless Endeavor deals damage equal to that result to
//! each creature. Then create a number of Treasure tokens equal to the other result."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("RecklessEndeavor.RecklessEndeavorEffect", apply).tokens(&["TreasureToken"])];

/// Rolls two d12, lets the controller choose which result deals damage to each creature, and creates Treasure tokens
/// equal to the other result.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let first = roll_die(game, you, 12, src);
    let second = roll_die(game, you, 12, src);
    let use_first = if first != second {
        choose_use(game, d, you, "Choose a number to deal damage to each creature")?
    } else {
        false
    };
    let (damage, treasures) = if use_first { (first, second) } else { (second, first) };
    let creatures: Vec<ObjId> =
        game.battlefield.iter().copied().filter(|&p| game.has_type(p, CardType::Creature)).collect();
    for creature in creatures {
        deal_damage(game, src, Target::Obj(creature), damage, false);
    }
    if let Some(token) = cx.tokens.first().filter(|_| treasures > 0) {
        cx.create_tokens(game, d, token, treasures);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
