//! Gallifrey Stands: "When Gallifrey Stands enters, return all Doctor cards from your graveyard to your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GallifreyStands.GallifreyStandsReturnEffect", apply)];

/// Returns all Doctor cards from the controller's graveyard to their hand.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| game.has_subtype(c, "Doctor"))
        .collect();
    for c in cards {
        if game.obj(c).zone == Zone::Graveyard {
            game.move_to(c, Zone::Hand);
        }
    }
    Some(())
}
