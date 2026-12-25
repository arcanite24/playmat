//! Arcane Artisan: "{2}{U}, {T}: Target player draws a card, then exiles a card from their hand. If a creature card
//! is exiled this way, that player creates a token that's a copy of that card. When Arcane Artisan leaves the
//! battlefield, exile all tokens created with it at the beginning of the next end step."

use super::*;

const EXILE_HANDLER: &str = "ArcaneArtisan.ArcaneArtisanExileEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ArcaneArtisan.ArcaneArtisanCreateTokenEffect", apply),
    Handler::trigger(
        "ArcaneArtisan.ArcaneArtisanLeavesBattlefieldTriggeredAbility",
        "new LeavesBattlefieldTriggeredAbility(new ArcaneArtisanScheduleExileEffect())",
        any_batch,
    ),
    Handler::effect("ArcaneArtisan.ArcaneArtisanScheduleExileEffect", schedule_exile),
    Handler::effect(EXILE_HANDLER, exile_tokens),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    draw(game, player, 1);
    let hand = game.player(player).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, player, &hand, &hand, 1, 1, "a card from your hand to exile")?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    let is_creature = game.has_type(card, CardType::Creature);
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile || !is_creature {
        return Some(());
    }
    let before: Vec<ObjId> = game.battlefield.iter().copied().collect();
    token_copy(game, d, card, player, None);
    if d.stopped() {
        return None;
    }
    let (src, src_zcc) = cx.source;
    let added: Vec<ObjId> =
        game.battlefield.iter().copied().filter(|id| !before.contains(id) && game.obj(*id).token).collect();
    for tok in added {
        game.exiled_for_source.push((src, src_zcc, tok));
    }
    Some(())
}

fn schedule_exile(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let eff: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": EXILE_HANDLER})).ok()?;
    let delayed = crate::state::Delayed {
        rule: "At the beginning of the next end step, exile all tokens created with {this}.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![eff],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), cx.controller()) });
    Some(())
}

fn exile_tokens(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, src_zcc) = cx.source;
    let tokens: Vec<ObjId> = game
        .exiled_for_source
        .iter()
        .filter_map(|&(s, z, t)| {
            if s == src && (z == src_zcc || z + 1 == src_zcc) && game.obj(t).zone == Zone::Battlefield {
                Some(t)
            } else {
                None
            }
        })
        .collect();
    for tok in tokens {
        game.move_to(tok, Zone::Exile);
    }
    Some(())
}
