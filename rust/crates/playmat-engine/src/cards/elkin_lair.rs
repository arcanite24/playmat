//! Elkin Lair: "At the beginning of each player's upkeep, that player exiles a card at random from their hand. The
//! player may play that card this turn. At the beginning of the next end step, if the player hasn't played the card,
//! they put it into their graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ElkinLair.ElkinLairUpkeepEffect", apply_upkeep),
    Handler::effect("ElkinLair.ElkinLairPutIntoGraveyardEffect", apply_put_into_graveyard),
];

/// Exiles a random card from the active player's hand, lets them play it this turn, and schedules a delayed trigger
/// to put it into their graveyard at the beginning of the next end step if it is still exiled.
fn apply_upkeep(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(active) = cx.player(0).or(game.active) else { return Some(()) };
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let hand = game.player(active).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let idx = if hand.len() > 1 { game.rng.next_int_bound(hand.len() as i32) as usize } else { 0 };
    let card = hand[idx];
    let (src, zcc) = cx.source;
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let turn = game.turn;
    let o = game.obj_mut(card);
    o.exiled_with = Some((src, zcc));
    o.may_play = Some((active, turn));
    o.may_play_end_step = false;
    o.may_play_while = None;
    game.exiled_for_source.push((src, zcc, card));
    let Ok(handler) = serde_json::from_value(serde_json::json!("ElkinLair.ElkinLairPutIntoGraveyardEffect")) else {
        return Some(());
    };
    let delayed = Delayed {
        rule: "At the beginning of the next end step, if the player hasn't played the card, they put it into their graveyard.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::CardEffect {
            handler,
            args: Vec::new(),
            tokens: Vec::new(),
            effects: Vec::new(),
            filters: Vec::new(),
        }],
        source_zcc: zcc,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, cx.controller()) });
    Some(())
}

/// Puts all cards still exiled with Elkin Lair into their owners' graveyards.
fn apply_put_into_graveyard(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    let cards: Vec<ObjId> = game
        .exiled_for_source
        .iter()
        .copied()
        .filter(|&(s, z, c)| s == src && z == zcc && game.obj(c).zone == Zone::Exile)
        .map(|(_, _, c)| c)
        .collect();
    for c in cards {
        game.move_to(c, Zone::Graveyard);
    }
    Some(())
}
