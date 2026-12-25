//! Blink: "I, III: Choose target creature. Its owner shuffles it into their library, then investigates."
//! Also implements `AlienAngelToken.AlienAngelTokenEffect`: "this token isn't a creature until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Blink.BlinkEffect", apply).effects(&["new InvestigateEffect()"]),
    Handler::continuous(
        "AlienAngelToken.AlienAngelTokenEffect",
        is_self,
        Layer::SetCardTypes(remove_creature_type),
    )
    .and_layers(&[Layer::SetSubTypes(remove_creature_subtypes)])
    .on_start(record_self),
];

fn record_self(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let zcc = game.obj(cx.source).zcc;
    Some(vec![(Target::Obj(cx.source), zcc)])
}

fn is_self(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

fn remove_creature_type(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<CardType>> {
    let kept: Vec<CardType> = game
        .obj(id)
        .def
        .types
        .iter()
        .copied()
        .filter(|&t| t != CardType::Creature)
        .collect();
    Some(kept)
}

fn remove_creature_subtypes(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let kept: Vec<String> = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| crate::card::NON_CREATURE_TYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    Some(kept)
}

/// Shuffle the target creature into its owner's library, then its owner investigates.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield || game.obj(target).phased_out {
        return Some(());
    }
    let owner = game.obj(target).owner;
    to_library(game, target, true);
    let mut library = game.player(owner).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(owner).library = library;
    cx.run_as(game, d, cx.effects, owner);
    (!d.stopped()).then_some(())
}
