//! Mosswort Bridge: `MosswortBridgeTotalPowerCondition` is true when creatures you control have total power 10 or greater.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "MosswortBridge.MosswortBridgeTotalPowerCondition",
    total_power_ten,
)];

fn total_power_ten(game: &Game, you: Seat, _source: ObjId) -> bool {
    let total: i32 = game
        .battlefield
        .iter()
        .filter(|&&id| game.obj(id).controller == you && game.has_type(id, CardType::Creature))
        .map(|&id| game.power_toughness(id).0)
        .sum();
    total >= 10
}
