//! Duplicant: "Imprint: When Duplicant enters, you may exile target nontoken creature. As long as a card exiled with
//! Duplicant is a creature card, Duplicant has the power, toughness, and creature types of the last creature card
//! exiled with it. It's still a Shapeshifter."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Duplicant.DuplicantExileTargetEffect", apply),
    Handler::continuous(
        "Duplicant.DuplicantContinuousEffect",
        affects_self_with_creature,
        Layer::Type(imprinted_subtypes),
    )
    .and_layers(&[Layer::SetPt(imprinted_pt)]),
];

/// Exiles the targeted nontoken creature and links it to Duplicant via `exiled_with` (imprint).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield || !cx.source_on_battlefield(game) {
        return Some(());
    }
    game.move_to(target, Zone::Exile);
    if game.obj(target).zone == Zone::Exile {
        game.obj_mut(target).exiled_with = Some(cx.source);
    }
    Some(())
}

/// Returns the last card exiled with Duplicant if it is a creature card.
fn imprinted_creature(game: &Game, source: ObjId) -> Option<ObjId> {
    let zcc = game.obj(source).zcc;
    game.exile
        .iter()
        .rev()
        .copied()
        .find(|&c| game.obj(c).exiled_with == Some((source, zcc)))
        .filter(|&c| game.obj(c).def.is(CardType::Creature))
}

fn affects_self_with_creature(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && game.obj(id).zone == Zone::Battlefield && imprinted_creature(game, cx.source).is_some()
}

fn imprinted_subtypes(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<String> {
    let Some(card) = imprinted_creature(game, cx.source) else {
        return Vec::new();
    };
    game.obj(card)
        .def
        .subtypes
        .iter()
        .filter(|s| !crate::card::NON_CREATURE_TYPES.contains(&s.as_str()))
        .cloned()
        .collect()
}

fn imprinted_pt(game: &Game, cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    let Some(card) = imprinted_creature(game, cx.source) else {
        return (2, 4);
    };
    let def = &game.obj(card).def;
    (def.power, def.toughness)
}
