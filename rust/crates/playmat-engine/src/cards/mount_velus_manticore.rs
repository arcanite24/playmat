//! Mount Velus Manticore: "At the beginning of combat on your turn, you may discard a card. When you do, Mount Velus
//! Manticore deals X damage to any target, where X is the number of card types the discarded card has."

use super::*;
use crate::card::TargetDef;

pub const HANDLERS: &[Handler] = &[Handler::effect("MountVelusManticore.MountVelusManticoreEffect", apply)];

/// Lets the controller discard up to one card; if one is discarded, fires a reflexive triggered ability dealing damage
/// equal to the number of card types on the discarded card to any target.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &hand, &hand, 0, 1, &item_rule(game, cx.item))?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    let mut types: Vec<CardType> = game.obj(card).def.types.clone();
    types.sort_by_key(|t| *t as u8);
    types.dedup();
    let count = types.len() as i32;
    discard_card(game, you, card);
    game.discarded_cards();
    let delayed = Delayed {
        rule: "{this} deals X damage to any target, where X is the number of card types the discarded card has.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::DamageTargetEffect { amount: Amount::Fixed(count) }],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![TargetDef::TargetAnyTarget {
            min: 1,
            max: 1,
            another: false,
            not_first: false,
            distribute: None,
            x_count: false,
            count: None,
        }],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}
