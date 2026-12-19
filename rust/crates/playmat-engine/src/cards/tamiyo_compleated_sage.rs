//! Tamiyo, Compleated Sage: "-X: Exile target nonland permanent card with mana value X from your graveyard. Create a
//! token that's a copy of that card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TamiyoCompleatedSage.TamiyoCompleatedSageEffect", apply)];

/// Exiles the targeted nonland permanent card from your graveyard and creates a token copy of it.
/// Matches Java by creating the token copy even if a replacement effect moved the card somewhere other than exile.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    game.move_to(card, Zone::Exile);
    token_copy_with(game, d, card, you, None, false);
    if d.stopped() {
        return None;
    }
    Some(())
}
