//! Lim-Dul's Vault: "Look at the top five cards of your library. As many times as you choose, you may pay 1 life, put
//! those cards on the bottom of your library in any order, then look at the top five cards of your library. Then
//! shuffle and put the last cards you looked at this way on top in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LimDulsVault.LimDulsVaultEffect", apply)];

/// Repeatedly lets the controller look at the top five cards of their library, pay 1 life to put them on the bottom in
/// any order, and finally shuffle and put the last set on top in any order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let src_zcc = cx.source.1;
    loop {
        let cards: Vec<ObjId> = game.player(you).library.iter().take(5).copied().collect();
        if !cards.is_empty() {
            game.looked_at.push(crate::state::LookedAt {
                viewer: you,
                source: src,
                zcc: src_zcc,
                bare: false,
                cards: cards.clone(),
            });
        }
        let do_again = choose_use(game, d, you, "Pay 1 life and look at the next 5 cards?")?;
        if do_again {
            lose_life(game, you, 1);
            if !put_on_library(game, d, you, &cards, false, true) {
                return None;
            }
        } else {
            let mut library = std::mem::take(&mut game.player_mut(you).library);
            game.rng.shuffle(&mut library);
            game.player_mut(you).library = library;
            if !put_on_library(game, d, you, &cards, true, true) {
                return None;
            }
            break;
        }
    }
    Some(())
}
