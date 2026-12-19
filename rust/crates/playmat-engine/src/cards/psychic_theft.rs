//! Psychic Theft: "Target player reveals their hand. You choose an instant or sorcery card from it and exile that
//! card. You may cast that card for as long as it remains exiled. At the beginning of the next end step, if you
//! haven't cast the card, return it to its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PsychicTheft.PsychicTheftEffect", apply)
    .filters(&["StaticFilters.FILTER_CARD_INSTANT_OR_SORCERY"])];

/// Reveals target player's hand, exiles a chosen instant or sorcery card, lets the controller cast it while exiled,
/// and schedules returning it from this source's exile zone at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    let (src, src_zcc) = cx.source;
    let hand = game.player(opp).hand.clone();
    if !hand.is_empty() {
        let zcc = game.obj(src).zcc;
        game.revealed.push(crate::state::Revealed {
            source: src,
            zcc,
            paren: false,
            cards: hand.iter().map(|&c| (c, Zone::Hand)).collect(),
        });
    }
    let matching: Vec<ObjId> = hand
        .iter()
        .copied()
        .filter(|&c| game.filter_matches(&cx.filters[0], you, Some(src), c))
        .collect();
    if matching.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let Some(&card) = choose_cards(game, d, you, &hand, &matching, 1, 1, &rule)?.first() else {
        return Some(());
    };
    game.move_to(card, Zone::Exile);
    if game.obj(card).token || game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    game.exiled_for_source.push((src, src_zcc, card));
    {
        let o = game.obj_mut(card);
        o.exiled_with = Some((src, src_zcc));
        o.may_play = Some((you, u32::MAX));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.cast_only = true;
    }
    // Once cast, the card leaves exile so ReturnFromExileForSourceEffect only returns it if still exiled.
    let delayed = Delayed {
        rule: "At the beginning of the next end step, if you haven't cast it, return it to its owner's hand.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ReturnFromExileForSourceEffect { zone: "hand".into() }],
        source_zcc: src_zcc,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    Some(())
}
