//! Weatherseed Totem: "When Weatherseed Totem is put into a graveyard from the battlefield, if it was a creature,
//! return this card to its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "WeatherseedTotem.WeatherseedTotemCondition",
    was_creature,
)];

fn was_creature(game: &Game, _you: Seat, source: ObjId) -> bool {
    if let Some(left) = game.watch.left_battlefield.iter().rev().find(|l| l.id == source) {
        return left.creature;
    }
    game.obj(source)
        .lki_def
        .as_ref()
        .is_some_and(|d| d.is(CardType::Creature))
}
