//! Curse of Conformity: "Enchant player. Nonlegendary creatures enchanted player controls have base power and
//! toughness 3/3 and lose all creature types."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "CurseOfConformity.CurseOfConformityEffect",
    is_affected,
    Layer::SetSubTypes(lose_creature_types),
)
.and_layers(&[Layer::SetPt(set_pt)])];

/// Matches nonlegendary creatures controlled by the enchanted player.
fn is_affected(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    let Some(enchanted) = game.attached_player(cx.source) else {
        return false;
    };
    let o = game.obj(id);
    o.zone == Zone::Battlefield
        && !o.phased_out
        && o.controller == enchanted
        && game.has_type(id, CardType::Creature)
        && !game.has_supertype(id, "LEGENDARY")
}

/// Removes all creature subtypes while preserving non-creature subtypes.
fn lose_creature_types(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let out: Vec<String> = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| crate::card::NON_CREATURE_TYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    Some(out)
}

/// Sets base power and toughness to 3/3 in Layer 7b.
fn set_pt(_: &Game, _: &StaticCx, _: ObjId) -> (i32, i32) {
    (3, 3)
}
