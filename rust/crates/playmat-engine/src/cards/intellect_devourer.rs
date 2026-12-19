//! Intellect Devourer: "Devour Intellect: When Intellect Devourer enters the battlefield, each opponent exiles a card
//! from their hand until Intellect Devourer leaves the battlefield. Body Thief: You may play lands and cast spells from
//! among cards exiled with Intellect Devourer. If you cast a spell this way, you may spend mana as though it were mana
//! of any color to cast it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("IntellectDevourer.IntellectDevourerExileEffect", apply)];

/// Each opponent chooses a card from their hand (while Intellect Devourer is still on the battlefield), then all
/// chosen cards are exiled simultaneously until it leaves the battlefield. The controller may play lands and cast
/// spells from among those cards, spending mana as though it were mana of any color.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let opponents = game.opponents_of(you);
    let rule = item_rule(game, cx.item);
    let mut chosen_all: Vec<ObjId> = Vec::new();
    for opp in &opponents {
        let hand = game.player(*opp).hand.clone();
        if hand.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, *opp, &hand, &hand, 1, 1, &rule)?;
        if let Some(&c) = chosen.first() {
            chosen_all.push(c);
        }
    }
    for card in chosen_all {
        if game.obj(card).zone != Zone::Hand {
            continue;
        }
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            game.exiled_for_source.push((src, zcc, card));
            game.exiled_until_leaves.push((src, zcc, card));
            game.return_to_hand.push(card);
            let o = game.obj_mut(card);
            o.exiled_with = Some((src, zcc));
            o.may_play = Some((you, u32::MAX));
            o.may_play_end_step = false;
            o.may_play_while = None;
            o.any_mana = true;
            o.cast_only = false;
        }
    }
    Some(())
}
