//! Kindle the Carnage: "Discard a card at random. If you do, Kindle the Carnage deals damage equal to that card's
//! mana value to each creature. You may repeat this process any number of times."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KindleTheCarnage.KindleTheCarnageEffect", apply)];

/// Repeatedly lets the controller discard a card at random and deals damage equal to its mana value to each creature.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    while !game.player(you).hand.is_empty()
        && choose_use(game, d, you, "Discard a card randomly from your hand?")?
    {
        let discarded = discard_at_random(game, you, 1);
        if let Some(&card) = discarded.first() {
            let mv = game.obj(card).def.mana_value() as i32;
            if mv > 0 {
                let creatures: Vec<ObjId> = game
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&o| game.has_type(o, CardType::Creature))
                    .collect();
                for c in creatures {
                    deal_damage(game, src, Target::Obj(c), mv, false);
                }
            }
        }
    }
    Some(())
}
