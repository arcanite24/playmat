//! Excavation Technique: "Destroy target nonland permanent. Its controller creates two Treasure tokens."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[Handler::effect("ExcavationTechnique.ExcavationTechniqueEffect", apply)
    .tokens(&["TreasureToken"])];

/// Destroys the targeted nonland permanent, then its controller creates two Treasure tokens.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let ctrl = game.obj(target).controller;
    destroy(game, target);
    let e = EffectDef::CreateTokenEffect {
        token: cx.tokens[0].clone(),
        amount: Amount::Fixed(2),
        tapped_and_attacking: false,
        tapped: false,
        attacking: false,
        sacrifice_at_end_of_combat: false,
        sacrifice_at_next_end_step: false,
        haste_until_end_of_turn: false,
        also: None,
        additional_tokens: Vec::new(),
        attach_source: None,
    };
    cx.run_as(game, d, &[e], ctrl);
    if d.stopped() {
        return None;
    }
    Some(())
}
