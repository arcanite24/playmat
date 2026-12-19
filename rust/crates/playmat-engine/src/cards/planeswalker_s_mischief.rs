//! Planeswalker's Mischief: "{3}{U}: Target opponent reveals a card at random from their hand. If it's an instant or
//! sorcery card, exile it. You may cast it without paying its mana cost for as long as it remains exiled. At the
//! beginning of the next end step, if you haven't cast it, return it to its owner's hand. Activate only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("PlaneswalkersMischief.PlaneswalkersMischiefEffect", apply)];

/// Reveals a card at random from target opponent's hand. If it is an instant or sorcery, exiles it, lets you cast it
/// without paying its mana cost while it remains exiled, and returns it to its owner's hand at the beginning of the
/// next end step if you haven't cast it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let hand = game.player(opp).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let idx = if hand.len() > 1 { game.rng.next_int_bound(hand.len() as i32) as usize } else { 0 };
    let revealed = hand[idx];
    log::inform(game, format!("Planeswalker's Mischief: {} reveals {}", log::player(opp), log::object(game, revealed)));
    if game.has_type(revealed, CardType::Instant) || game.has_type(revealed, CardType::Sorcery) {
        game.move_to(revealed, Zone::Exile);
        if game.obj(revealed).zone != Zone::Exile {
            return Some(());
        }
        let controller = cx.controller();
        let src = cx.source;
        let exiled_zcc = game.obj(revealed).zcc;
        game.exiled_for_source.push((src.0, src.1, revealed));
        let o = game.obj_mut(revealed);
        o.may_play = Some((controller, u32::MAX));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.play_free = true;
        o.cast_only = true;
        let delayed = Delayed {
            rule: "At the beginning of the next end step, if you haven't cast it, return it to its owner's hand."
                .into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::ReturnFromExileForSourceEffect { zone: "hand".into() }],
            source_zcc: src.1,
            fixed: vec![(revealed, exiled_zcc)],
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src.0, controller) });
    }
    Some(())
}
