//! Padishah Emperor Shaddam IV: "At the beginning of your end step, destroy target creature with the greatest
//! power among creatures your opponents control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "PadishahEmperorShaddamIV.PadishahEmperorShaddamIVGreatestPowerPredicate",
    is_greatest_power,
)];

fn is_greatest_power(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let greatest = game
        .battlefield
        .iter()
        .filter(|&&oid| game.obj(oid).controller != you && game.has_type(oid, CardType::Creature))
        .map(|&oid| game.power_toughness(oid).0)
        .max()
        .unwrap_or(i32::MIN);
    game.power_toughness(id).0 >= greatest
}
