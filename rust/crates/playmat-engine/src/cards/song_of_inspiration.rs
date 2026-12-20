//! Song of Inspiration: "Choose up to two target permanent cards in your graveyard. Roll a d20 and add the total mana
//! value of those cards.
//! 1-14 | Return those cards to your hand.
//! 15+ | Return those cards to your hand. You gain life equal to their total mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SongOfInspiration.SongOfInspirationEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards = cx.objs(0);
    let total_mv: i32 = cards.iter().map(|c| game.obj(*c).def.mana_value() as i32).sum();
    let result = roll_die(game, you, 20, cx.source_id());
    for c in cards {
        if game.obj(c).zone == Zone::Graveyard {
            game.move_to(c, Zone::Hand);
        }
    }
    if result + total_mv >= 15 {
        gain_life(game, you, total_mv);
    }
    Some(())
}
