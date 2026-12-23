//! Nether Shadow: "At the beginning of your upkeep, if Nether Shadow is in your graveyard with three or more creature
//! cards above it, you may put Nether Shadow onto the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "NetherShadow.NetherShadowTriggerdAbility",
    "new BeginningOfUpkeepTriggeredAbility(Zone.GRAVEYARD, TargetController.YOU, new ReturnSourceFromGraveyardToBattlefieldEffect(), true)",
    three_creatures_above,
)];

/// Graveyard is stored bottom-to-top (`push` appends on top), so cards above `item.card` are the slice after it.
/// Checked both when triggering and when resolving (intervening-if).
fn three_creatures_above(game: &Game, item: &StackItem) -> bool {
    let gy = &game.player(item.controller).graveyard;
    let Some(pos) = gy.iter().position(|&id| id == item.card) else {
        return false;
    };
    gy[pos + 1..].iter().filter(|&&id| game.has_type(id, CardType::Creature)).count() >= 3
}
