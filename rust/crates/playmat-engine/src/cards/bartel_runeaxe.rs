//! Bartel Runeaxe: "Vigilance. Bartel Runeaxe can't be the target of Aura spells."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::rule("BartelRuneaxe.BartelRuneaxeEffect", Rule::CantBeTargeted(aura_spell))];

/// `TARGET`: this permanent can't be the target of Aura spells on the stack
fn aura_spell(game: &Game, cx: &StaticCx, _seat: Seat, id: ObjId, src: ObjId) -> bool {
    id == cx.source
        && game.obj(src).zone == Zone::Stack
        && game.stack.iter().any(|i| i.card == src && i.ability.is_none())
        && game.has_subtype(src, "Aura")
}
