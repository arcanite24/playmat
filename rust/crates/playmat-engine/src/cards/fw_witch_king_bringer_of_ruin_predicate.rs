//! `WitchKingBringerOfRuinPredicate`: permanent has power less than or equal to the least power
//! among creatures you control (0 if you control none).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("WitchKingBringerOfRuinPredicate", pred)];

fn pred(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let min_power = game
        .battlefield
        .iter()
        .filter(|&&oid| game.obj(oid).controller == you && game.has_type(oid, CardType::Creature))
        .map(|&oid| game.power_toughness(oid).0)
        .min()
        .unwrap_or(0);
    game.power_toughness(id).0 <= min_power
}
