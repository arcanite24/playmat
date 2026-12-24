//! Rampaging Raptor: "Whenever Rampaging Raptor deals combat damage to an opponent, it deals that much damage to
//! target planeswalker that player controls or battle that player protects."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::target(
    "RampagingRaptor.RampagingRaptorTargetAdjuster",
    "new TargetPermanent()",
    can_target,
)];

/// `RampagingRaptorTargetAdjuster`: a planeswalker the opponent controls or a battle the opponent protects.
fn can_target(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let o = game.obj(id);
    if o.zone != Zone::Battlefield {
        return false;
    }
    (game.has_type(id, CardType::Planeswalker) && o.controller != you)
        || (game.has_type(id, CardType::Battle) && o.protector.is_some_and(|p| p != you))
}
