//! Dokuchi Silencer:
//! "Ninjutsu {1}{B}
//! Whenever Dokuchi Silencer deals combat damage to a player, you may discard a creature card. When you do, destroy
//! target creature or planeswalker that player controls."

use super::*;
use crate::card::{Filter, Pred, TargetDef};

const DESTROY: &str = "DokuchiSilencer.DokuchiSilencerDestroyEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "DokuchiSilencer.DokuchiSilencerTriggeredAbility",
        "new DealsCombatDamageToAPlayerTriggeredAbility(new DokuchiSilencerEffect(), false, true)",
        any_batch,
    ),
    Handler::effect("DokuchiSilencer.DokuchiSilencerEffect", apply),
    Handler::effect("DokuchiSilencer.DokuchiSilencerDestroyEffect", destroy_target),
];

/// Offers to discard a creature card from your hand. When you do, creates a reflexive trigger targeting a creature or
/// planeswalker controlled by the player Dokuchi Silencer dealt combat damage to.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opponent) = cx.player(0) else { return Some(()) };
    let creatures: Vec<ObjId> = game
        .player(you)
        .hand
        .iter()
        .copied()
        .filter(|c| game.has_type(*c, CardType::Creature))
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    if !choose_use(game, d, you, "Discard a creature card?")? {
        return Some(());
    }
    let q = Query::Cards { objs: creatures.clone(), required: true };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Obj(o) if creatures.contains(&o) => break o,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    discard_card(game, you, chosen);
    game.discarded_cards();
    let filter = Filter::of(vec![
        Pred::Or { xs: vec![Pred::Type { t: CardType::Creature }, Pred::Type { t: CardType::Planeswalker }] },
        Pred::Controller { who: "opponent".into() },
    ]);
    let target = TargetDef::TargetPermanent {
        filter,
        min: 1,
        max: 1,
        distribute: None,
        x_count: false,
        count: None,
    };
    let effect: EffectDef = serde_json::from_value(
        serde_json::json!({"class": "CardEffect", "handler": DESTROY, "args": [opponent.to_string()]}),
    )
    .ok()?;
    let delayed = Delayed {
        rule: "Destroy target creature or planeswalker that player controls.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![effect],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![target],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}

/// Destroys the targeted creature or planeswalker if it is still controlled by the damaged player.
fn destroy_target(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    let Ok(opponent) = cx.args.first()?.parse::<Seat>() else { return Some(()) };
    if game.obj(target).zone == Zone::Battlefield
        && game.obj(target).controller == opponent
        && (game.has_type(target, CardType::Creature) || game.has_type(target, CardType::Planeswalker))
    {
        cx.run(game, d, &[EffectDef::DestroyTargetEffect]);
    }
    Some(())
}
