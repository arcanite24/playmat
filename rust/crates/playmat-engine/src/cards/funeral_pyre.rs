//! Funeral Pyre: "Exile target card from a graveyard. Its owner creates a 1/1 white Spirit creature
//! token with flying."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("FuneralPyre.FuneralPyreEffect", apply).tokens(&["SpiritWhiteToken"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else {
        return Some(());
    };
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let owner = game.obj(card).owner;
    game.move_to(card, Zone::Exile);
    if !game.player(owner).lost {
        let e = EffectDef::CreateTokenEffect {
            token: token.clone(),
            amount: crate::card::Amount::Fixed(1),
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
        cx.run_as(game, d, &[e], owner);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
