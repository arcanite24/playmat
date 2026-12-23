//! Savage Order: "As an additional cost to cast this spell, sacrifice a creature with power 4 or greater. Search
//! your library for a Dinosaur creature card, put it onto the battlefield, then shuffle. It gains indestructible
//! until your next turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SavageOrder.SavageOrderEffect", apply)
    .filters(&["new FilterCreatureCard(SubType.DINOSAUR)"])
    .effects(&["new GainAbilityTargetEffect(IndestructibleAbility.getInstance(), Duration.UntilYourNextTurn)"])];

/// Searches your library for a Dinosaur creature card, puts it onto the battlefield, gives it indestructible until
/// your next turn, then shuffles your library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(filter) = cx.filters.first().cloned() else {
        return Some(());
    };
    let found = search_library(game, d, you, &filter, 0, 1, cx.source_id())?;
    for card in found {
        if game.obj(card).zone == Zone::Library {
            put_onto_battlefield(game, d, card, you);
            if game.obj(card).zone == Zone::Battlefield {
                cx.run_on(game, d, cx.effects, vec![Target::Obj(card)]);
            }
        }
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
