//! Edgar's Awakening: "Return target creature card from your graveyard to the battlefield. When you discard Edgar's
//! Awakening, you may pay {B}. When you do, return target creature card from your graveyard to your hand."

use super::*;
use crate::card::{Filter, ManaCost, Pred, TargetDef};

const RETURN_HANDLER: &str = "EdgarsAwakening.EdgarsAwakeningReturnEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "EdgarsAwakening.EdgarsAwakeningTriggeredAbility",
        "new OrTriggeredAbility(Zone.ALL, new EdgarsAwakeningEffect(), new DiscardCardControllerTriggeredAbility(null, false))",
        is_self,
    ),
    Handler::effect("EdgarsAwakening.EdgarsAwakeningEffect", apply),
    Handler::effect(RETURN_HANDLER, return_to_hand),
];

/// Triggers only when this card itself is the card discarded.
fn is_self(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    item.discarded == Some(item.card)
}

/// Asks "Pay {B}?" (`DoWhenCostPaid`); if paid, fires the reflexive trigger targeting a creature card in your
/// graveyard (`ReflexiveTriggeredAbility.getRule` uppercases the first letter and appends `.`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if !choose_use(game, d, you, "Pay {B}?")? {
        return Some(());
    }
    let cost = ManaCost::parse("{B}").ok()?;
    let before = game.clone();
    if !pay_mana(game, d, you, &cost) {
        if d.stopped() {
            return None;
        }
        *game = before;
        return Some(());
    }
    let filter = Filter::of(vec![Pred::Type { t: CardType::Creature }, Pred::Owner { who: "you".into() }]);
    let target = TargetDef::TargetCardInGraveyard {
        filter,
        min: 1,
        max: 1,
        single: false,
        max_x: false,
        x_count: false,
        count: None,
        permanents: None,
        exiled: None,
    };
    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": RETURN_HANDLER})).ok()?;
    let delayed = Delayed {
        rule: "Return target creature card from your graveyard to your hand.".into(),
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

/// Returns the targeted creature card from your graveyard to your hand.
fn return_to_hand(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone == Zone::Graveyard {
        game.move_to(target, Zone::Hand);
    }
    Some(())
}
