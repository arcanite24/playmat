//! Karplusan Strider: "Karplusan Strider can't be the target of blue or black spells."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("KarplusanStrider.KarplusanStriderEffect", Rule::CantBeTargeted(blue_or_black_spell))];

/// `TARGET`: this permanent on the battlefield can't be targeted by a blue or black spell on the stack.
fn blue_or_black_spell(game: &Game, cx: &StaticCx, _seat: Seat, id: ObjId, src: ObjId) -> bool {
    let spell = game.obj(src).zone == Zone::Stack && game.stack.iter().any(|i| i.card == src && i.ability.is_none());
    spell
        && id == cx.source
        && game.obj(id).zone == Zone::Battlefield
        && game.colors(src).iter().any(|c| matches!(c, Color::U | Color::B))
}
