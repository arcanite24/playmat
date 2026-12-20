//! Audacious Swap: "The owner of target nonenchantment permanent shuffles it into their library, then exiles the top
//! card of their library. If it's a land card, they put it onto the battlefield. Otherwise, they may cast it without
//! paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AudaciousSwap.AudaciousSwapEffect", apply)];

/// Shuffles the target permanent into its owner's library, exiles the top card of that library, and either offers to
/// cast it for free (if nonland) or offers to put it onto the battlefield (if land).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let owner = game.obj(perm).owner;
    to_library(game, perm, true);
    let mut library = game.player(owner).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(owner).library = library;
    let Some(card) = game.player(owner).library.first().copied() else { return Some(()) };
    game.move_to(card, Zone::Exile);
    if !game.has_type(card, CardType::Land) {
        super::breaching_dragonstorm::cast_for_free(game, d, owner, card, |_, _| true)?;
        return Some(());
    }
    let message = format!("Put {} onto the battlefield?", game.obj(card).name());
    if choose_use(game, d, owner, &message)? {
        put_onto_battlefield(game, d, card, owner);
    }
    (!d.stopped()).then_some(())
}
