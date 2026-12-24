//! Corpseweft: "{1}{B}, Exile one or more creature cards from your graveyard: Create a tapped X/X black Zombie Horror
//! creature token, where X is twice the number of cards exiled this way."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("Corpseweft.CorpseweftEffect", apply).tokens(&["CorpseweftZombieToken"])];

/// Create a tapped X/X black Zombie Horror creature token, where X is twice the number of cards exiled by the cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let amount = (cx.item.cost_exiled.len() as i32) * 2;
    if amount <= 0 {
        return Some(());
    }
    let Some(base) = cx.tokens.first() else {
        return Some(());
    };
    let mut token = base.clone();
    token.power = amount;
    token.toughness = amount;
    let e = EffectDef::CreateTokenEffect {
        token,
        amount: Amount::Fixed(1),
        tapped_and_attacking: false,
        tapped: true,
        attacking: false,
        sacrifice_at_end_of_combat: false,
        sacrifice_at_next_end_step: false,
        haste_until_end_of_turn: false,
        also: None,
        additional_tokens: Vec::new(),
        attach_source: None,
    };
    cx.run(game, d, &[e]);
    if d.stopped() {
        return None;
    }
    Some(())
}
