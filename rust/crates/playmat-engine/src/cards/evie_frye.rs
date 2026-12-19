//! Evie Frye: "{1}, {T}: Draw a card, then discard a card. When you discard a creature card this way, target creature
//! you control can't be blocked this turn."

use super::*;
use crate::card::Duration;

pub const HANDLERS: &[Handler] = &[Handler::effect("EvieFrye.EvieFryeEffect", apply)];

/// Draws a card, discards a card, and fires a reflexive trigger if a creature card was discarded.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    draw(game, you, 1);
    let discarded = discard(game, d, you, 1);
    if d.stopped() {
        return None;
    }
    let Some(&card) = discarded.first() else {
        return Some(());
    };
    let is_creature = game.obj(card).lki_def.as_ref().unwrap_or(&game.obj(card).def).is(CardType::Creature);
    if !is_creature {
        return Some(());
    }
    let target: TargetDef = serde_json::from_value(serde_json::json!({
        "class": "TargetPermanent",
        "filter": [{"p": "type", "t": "CREATURE"}, {"p": "controller", "who": "you"}]
    }))
    .ok()?;
    let delayed = Delayed {
        rule: "target creature you control can't be blocked this turn.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::CantBeBlockedTargetEffect { duration: Duration::EndOfTurn }],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![target],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}
