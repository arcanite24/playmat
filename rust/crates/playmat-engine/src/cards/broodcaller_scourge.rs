//! Broodcaller Scourge: "Flying. Whenever one or more Dragons you control deal combat damage to a player, you may
//! put a permanent card with mana value less than or equal to that damage from your hand onto the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "BroodcallerScourge.BroodcallerScourgePredicate",
    mv_le_damage,
)];

fn mv_le_damage(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let dmg = game.resolving_item.as_ref().map_or(0, |item| item.x);
    (game.obj(id).def.mana_value() as i32) <= dmg
}
