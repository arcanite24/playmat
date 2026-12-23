//! Beguiler of Wills: "{T}: Gain control of target creature with power less than or equal to the number of creatures
//! you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::target(
    "BeguilerOfWills.BeguilerOfWillsTarget",
    "new TargetPermanent(new FilterCreaturePermanent(\"creature with power less than or equal to the number of creatures you control\"))",
    can_target,
)];

fn can_target(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    if game.obj(id).zone != Zone::Battlefield || !game.has_type(id, CardType::Creature) {
        return false;
    }
    let count = game
        .battlefield
        .iter()
        .filter(|&&p| game.obj(p).controller == you && game.has_type(p, CardType::Creature))
        .count() as i32;
    game.power_toughness(id).0 <= count
}
