//! Tetsuo Umezawa: "Tetsuo Umezawa can't be the target of Aura spells. {U}{B}{B}{R}, {T}: Destroy target tapped or
//! blocking creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::rule(
    "TetsuoUmezawa.TetsuoUmezawaEffect",
    Rule::CantBeTargeted(aura_spell),
)];

fn aura_spell(game: &Game, cx: &StaticCx, _seat: Seat, id: ObjId, src: ObjId) -> bool {
    if id != cx.source {
        return false;
    }
    let is_spell = game.obj(src).zone == Zone::Stack && game.stack.iter().any(|i| i.card == src && i.ability.is_none());
    is_spell && game.has_subtype(src, "Aura")
}
