//! Kianne, Dean of Substance // Imbraham, Dean of Theory:
//! - Kianne: "{T}: Exile the top card of your library. If it's a land card, put it into your hand. Otherwise, put a
//!   study counter on it. {4}{G}: Create a 0/0 green and blue Fractal creature token. Put a +1/+1 counter on it for
//!   each different mana value among nonland cards you own in exile with study counters on them."
//! - Imbraham: "{X}{U}{U}, {T}: Exile the top X cards of your library and put a study counter on each of them. Then
//!   you may put a card you own in exile with a study counter on it into your hand."

use super::*;
use std::collections::HashSet;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("KianneDeanOfSubstance.KianneDeanOfSubstanceExileEffect", kianne_exile),
    Handler::value("KianneDeanOfSubstance.KianneDeanOfSubstanceValue", study_mana_values),
    Handler::effect("KianneDeanOfSubstance.ImbrahamDeanOfTheoryEffect", imbraham_exile),
];

/// Exiles the top card of your library; if it's a land card, puts it into your hand, else puts a study counter on it.
fn kianne_exile(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = game.player(you).library.first().copied() else { return Some(()) };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    if game.obj(card).is(CardType::Land) {
        game.move_to(card, Zone::Hand);
    } else {
        game.obj_mut(card).add_counters("study", 1);
    }
    Some(())
}

/// Counts distinct mana values among cards you own in exile with study counters on them.
/// Matches Java's `KianneDeanOfSubstanceValue.calculate` (no `!isLand` filter).
fn study_mana_values(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let mut values = HashSet::new();
    for &c in game.exile.iter() {
        let o = game.obj(c);
        if o.owner == you && o.counter("study") > 0 {
            values.insert(o.def.mana_value());
        }
    }
    values.len() as i32
}

/// Exiles the top X cards of your library, puts a study counter on each of them, then optionally puts a card you own
/// in exile with a study counter on it into your hand.
fn imbraham_exile(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let x = cx.item.x.max(0) as usize;
    let cards: Vec<ObjId> = game.player(you).library.iter().take(x).copied().collect();
    for &c in &cards {
        game.move_to(c, Zone::Exile);
    }
    for &c in &cards {
        if game.obj(c).zone == Zone::Exile {
            game.obj_mut(c).add_counters("study", 1);
        }
    }
    let can: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&c| {
            let o = game.obj(c);
            o.owner == you && o.counter("study") > 0
        })
        .collect();
    if can.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &can, &can, 0, 1, "card you own in exile with a study counter on it")?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Exile {
            game.move_to(card, Zone::Hand);
        }
    }
    Some(())
}
