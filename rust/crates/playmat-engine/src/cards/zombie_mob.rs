//! Zombie Mob: "When this creature enters, exile all creature cards from your graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ZombieMob.ZombieMobExileEffect", apply)];

/// Exiles every creature card from the controller's graveyard.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let cards: Vec<ObjId> = game
        .player(controller)
        .graveyard
        .iter()
        .copied()
        .filter(|id| game.has_type(*id, CardType::Creature))
        .collect();
    for c in cards {
        if game.obj(c).zone == Zone::Graveyard {
            game.move_to(c, Zone::Exile);
        }
    }
    Some(())
}
