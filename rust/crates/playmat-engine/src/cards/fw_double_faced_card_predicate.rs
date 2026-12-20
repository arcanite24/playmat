//! `DoubleFacedCardPredicate`: true for modal double-faced cards and transforming double-faced cards.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("DoubleFacedCardPredicate", double_faced_card)];

fn double_faced_card(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let o = game.obj(id);
    let def = o.front.as_ref().unwrap_or(&o.def);
    def.back.is_some() || def.transform_back.is_some()
}
