//! Glamdring: "Whenever equipped creature deals combat damage to a player, you may cast an instant or sorcery spell
//! from your hand with mana value less than or equal to that damage without paying its mana cost."

use super::*;
use crate::card::{Cmp, Filter};

pub const HANDLERS: &[Handler] = &[Handler::effect("Glamdring.GlamdringEffect", apply)];

/// Lets you cast an instant or sorcery spell from your hand with mana value at most the combat damage dealt for free.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let dmg = cx.item.x.max(0);
    let filter = Filter::of(vec![
        Pred::Or { xs: vec![Pred::Type { t: CardType::Instant }, Pred::Type { t: CardType::Sorcery }] },
        Pred::Mv { cmp: Cmp::OrLess, n: dmg },
    ]);
    if !cast_one_for_free(game, d, cx.controller(), cx.source_id(), &filter) {
        return None;
    }
    Some(())
}
