//! Kessig Cagebreakers: "Whenever Kessig Cagebreakers attacks, create a 2/2 green Wolf creature token that's tapped
//! and attacking for each creature card in your graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KessigCagebreakers.KessigCagebreakersEffect", apply)
    .tokens(&["WolfToken"])];

/// Creates one tapped and attacking 2/2 green Wolf token for each creature card in the controller's graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else {
        return Some(());
    };
    let you = cx.controller();
    let count = game
        .player(you)
        .graveyard
        .iter()
        .filter(|&&c| game.has_type(c, CardType::Creature))
        .count();
    let effect = EffectDef::CreateTokenEffect {
        token: token.clone(),
        amount: crate::card::Amount::Fixed(1),
        tapped_and_attacking: true,
        tapped: false,
        attacking: false,
        sacrifice_at_end_of_combat: false,
        sacrifice_at_next_end_step: false,
        haste_until_end_of_turn: false,
        also: None,
        additional_tokens: Vec::new(),
        attach_source: None,
    };
    for _ in 0..count {
        cx.run(game, d, std::slice::from_ref(&effect));
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
