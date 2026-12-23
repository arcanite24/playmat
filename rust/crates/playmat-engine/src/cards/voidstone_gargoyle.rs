//! Voidstone Gargoyle: "Flying. As Voidstone Gargoyle enters, choose a nonland card name. Spells with the chosen
//! name can't be cast. Activated abilities of sources with the chosen name can't be activated."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::rule("VoidstoneGargoyle.VoidstoneGargoyleReplacementEffect1", Rule::CantCast(cant_cast_named)),
    Handler::rule("VoidstoneGargoyle.VoidstoneGargoyleRuleModifyingEffect2", Rule::CantActivate(cant_activate_named)),
];

fn matches_chosen(game: &Game, src: ObjId, id: ObjId) -> bool {
    let Some(name) = game.obj(src).chosen_name.as_deref().filter(|n| !n.is_empty()) else {
        return false;
    };
    game.obj(id).name() == name
}

fn cant_cast_named(game: &Game, cx: &StaticCx, _seat: Seat, id: ObjId, _face: &CardDef) -> bool {
    matches_chosen(game, cx.source, id)
}

fn cant_activate_named(game: &Game, cx: &StaticCx, _seat: Seat, id: ObjId, _idx: usize) -> bool {
    matches_chosen(game, cx.source, id)
}
