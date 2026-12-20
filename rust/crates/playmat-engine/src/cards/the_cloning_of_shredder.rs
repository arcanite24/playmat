//! The Cloning of Shredder:
//! - I: "Exile target creature card from your graveyard. Create a token that's a copy of it, except it isn't legendary
//!   and is a Mutant in addition to its other types."
//! - II, III: "Create a token that's a copy of a card exiled with this Saga, except it isn't legendary and is a Mutant
//!   in addition to its other types."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TheCloningOfShredder.TheCloningOfShredderFirstEffect", first_effect),
    Handler::effect("TheCloningOfShredder.TheCloningOfShredderSecondEffect", second_effect),
];

/// Creates a nonlegendary token copy of `card` that is a Mutant in addition to its other types.
fn make_mutant_copy(game: &mut Game, d: &mut dyn Decider, card: ObjId, you: Seat) -> Option<()> {
    token_copy_modified(game, d, card, you, 1, &|def: &mut CardDef| {
        def.supertypes.retain(|s| s != "LEGENDARY");
        let can_gain = crate::card::NON_CREATURE_TYPES.contains(&"Mutant")
            || def.types.contains(&CardType::Creature)
            || def.types.contains(&CardType::Kindred);
        if can_gain && !def.subtypes.iter().any(|s| s == "Mutant") {
            def.subtypes.push("Mutant".into());
        }
    });
    if d.stopped() {
        return None;
    }
    Some(())
}

/// Chapter I: exiles the targeted creature card from your graveyard, links it to this Saga in `exiled_for_source`,
/// and creates a nonlegendary Mutant token copy of it.
fn first_effect(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    let (src, zcc) = cx.source;
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        game.exiled_for_source.push((src, zcc, card));
    }
    make_mutant_copy(game, d, card, you)
}

/// Chapters II and III: creates a nonlegendary Mutant token copy of a card exiled with this Saga.
/// Matches Java's switch on `exileZone.size()` (0: nothing, 1: that card, 2+: required non-target choice).
fn second_effect(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let mut exiled = Vec::new();
    for &(s, z, c) in &game.exiled_for_source {
        if s == src && z == zcc && game.obj(c).zone == Zone::Exile && !exiled.contains(&c) {
            exiled.push(c);
        }
    }
    let card = match exiled.len() {
        0 => return Some(()),
        1 => exiled[0],
        _ => loop {
            match ask(game, d, you, &Query::Cards { objs: exiled.clone(), required: true }) {
                Answer::Obj(o) if exiled.contains(&o) => break o,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        },
    };
    make_mutant_copy(game, d, card, you)
}
