//! Aisha of Sparks and Smoke: "Whenever Aisha of Sparks and Smoke deals combat damage, you may cast a sorcery spell
//! from your hand with mana value less than or equal to that damage without paying its mana cost."

use super::*;
use crate::card::{Cmp, Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("AishaOfSparksAndSmoke.AishaOfSparksAndSmokeEffect", apply)];

/// `castSpellWithAttributesForFree` over the hand for a sorcery with mana value less than `1 + damage` (`cx.item.x`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if game.player(you).hand.is_empty() {
        return Some(());
    }
    let filter = Filter::of(vec![
        Pred::Type { t: CardType::Sorcery },
        Pred::Mv { cmp: Cmp::FewerThan, n: 1 + cx.item.x },
    ]);
    if !cast_one_for_free(game, d, you, cx.source_id(), &filter) {
        return None;
    }
    Some(())
}
