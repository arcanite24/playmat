//! Perception Bobblehead: "{3}, {T}: Look at the top X cards of your library, where X is the number of Bobbleheads
//! you control. You may cast a spell with mana value 3 or less from among them without paying its mana cost. Put the
//! rest on the bottom of your library in a random order."

use super::*;
use crate::card::{Cmp, Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("PerceptionBobblehead.PerceptionBobbleheadEffect", apply)];

/// Looks at the top X cards of the controller's library (X = Bobbleheads controlled), offers to cast a spell with mana
/// value 3 or less for free from among them, and puts the rest on the bottom of the library in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let count = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).controller == you && game.has_subtype(o, "Bobblehead"))
        .count();
    if count < 1 {
        return Some(());
    }
    let mut cards: Vec<ObjId> = game.player(you).library.iter().copied().take(count).collect();
    if !cards.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        game.looked_at.push(crate::state::LookedAt {
            viewer: you,
            source: cx.source_id(),
            zcc,
            bare: false,
            cards: cards.clone(),
        });
    }
    let filter = Filter(vec![Pred::Mv { cmp: Cmp::FewerThan, n: 4 }]);
    if !cast_one_for_free_from(game, d, you, cx.source_id(), &filter, &cards) {
        return None;
    }
    cards.retain(|&c| game.obj(c).zone == Zone::Library);
    if !put_on_library(game, d, you, &cards, false, false) {
        return None;
    }
    Some(())
}
