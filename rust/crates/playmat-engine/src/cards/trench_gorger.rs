//! Trench Gorger: "When Trench Gorger enters, you may search your library for any number of land cards, exile them,
//! then shuffle. If you do, Trench Gorger has base power and base toughness each equal to the number of cards exiled
//! this way."

use super::*;
use crate::card::{CardType, Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("TrenchGorger.TrenchGorgerEffect", apply)];

/// Searches the controller's library for any number of land cards, exiles them, shuffles, and sets the source's base
/// power and toughness to the number of cards exiled this way while it remains on the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let filter = Filter::of(vec![Pred::Type { t: CardType::Land }]);
    let chosen = search_library(game, d, you, &filter, 0, usize::MAX, src)?;
    // XMage's `TrenchGorgerEffect` checks `if (!target.choose(...)) return false;`: `TargetImpl.choose` returns false
    // when 0 cards are chosen, so XMage skips both shuffling and setting base P/T to 0/0.
    if chosen.is_empty() {
        return Some(());
    }
    let mut count = 0i32;
    for card in chosen {
        game.move_to(card, Zone::Exile);
        count += 1;
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    if cx.source_on_battlefield(game) {
        let at = game.timestamp();
        let o = game.obj_mut(src);
        o.base_pt = Some((count, count));
        o.base_pt_at = at;
    }
    Some(())
}
