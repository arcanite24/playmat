//! Balduvian Dead: "{2}{R}, Exile a creature card from your graveyard: Create a 3/1 black and red Graveborn creature
//! token with haste. Sacrifice it at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("BalduvianDead.BalduvianDeadEffect", apply).tokens(&["GravebornToken"]),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(tok) = cx.tokens.first() else { return Some(()) };
    let e = EffectDef::CreateTokenEffect {
        token: tok.clone(),
        amount: Amount::Fixed(1),
        tapped_and_attacking: false,
        tapped: false,
        attacking: false,
        sacrifice_at_end_of_combat: false,
        sacrifice_at_next_end_step: true,
        haste_until_end_of_turn: false,
        also: None,
        additional_tokens: Vec::new(),
        attach_source: None,
    };
    cx.run(game, d, &[e]);
    Some(())
}
