//! Crystal Chimes: "{3}, {T}, Sacrifice Crystal Chimes: Return all enchantment cards from your graveyard to your
//! hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CrystalChimes.CrystalChimesEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let cards: Vec<ObjId> = game
        .player(controller)
        .graveyard
        .iter()
        .copied()
        .filter(|c| game.obj(*c).is(CardType::Enchantment))
        .collect();
    for c in cards {
        if game.obj(c).zone == Zone::Graveyard {
            game.move_to(c, Zone::Hand);
        }
    }
    Some(())
}
