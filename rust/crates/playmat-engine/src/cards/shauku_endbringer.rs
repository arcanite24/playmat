//! Shauku, Endbringer: "Flying. Shauku, Endbringer can't attack if there's another creature on the battlefield. At
//! the beginning of your upkeep, you lose 3 life. {T}: Exile target creature and put a +1/+1 counter on Shauku."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::restriction("ShaukuEndbringer.ShaukuEndbringerEffect", applies, &[Restrict::CantAttack(always_true)])];

fn applies(game: &Game, cx: &StaticCx, permanent: ObjId) -> bool {
    permanent == cx.source
        && game.battlefield.iter().any(|&id| id != cx.source && game.has_type(id, CardType::Creature))
}

fn always_true(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    true
}
