//! Veilstone Amulet: "Whenever you cast a spell, creatures you control can't be the targets of spells or abilities
//! your opponents control this turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("VeilstoneAmulet.VeilstoneAmuletEffect", Rule::CantBeTargeted(protected_creature))];

/// `TARGET`: stops opponents' spells or abilities from targeting any creature the controller controls this turn.
fn protected_creature(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _src: ObjId) -> bool {
    let o = game.obj(id);
    o.zone == Zone::Battlefield
        && o.controller == cx.controller
        && game.has_type(id, CardType::Creature)
        && cx.opponent(seat)
}
