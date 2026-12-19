//! Dream Eater: "When Dream Eater enters, surveil 4. When you do, you may return target nonland permanent an opponent
//! controls to its owner's hand."

use super::*;
use crate::card::{Filter, Pred, TargetDef};

const RETURN_HANDLER: &str = "DreamEater.DreamEaterReturnEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("DreamEater.DreamEaterEffect", apply),
    Handler::effect(RETURN_HANDLER, return_to_hand),
];

/// Fires a reflexive triggered ability targeting a nonland permanent an opponent controls.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let filter = Filter::of(vec![
        Pred::Not { x: Box::new(Pred::Type { t: CardType::Land }) },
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
    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": RETURN_HANDLER})).ok()?;
    let delayed = Delayed {
        rule: "You may return target nonland permanent an opponent controls to its owner's hand.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![effect],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![target],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), cx.controller()) });
    Some(())
}

/// Optional resolution of the reflexive trigger (`ReflexiveTriggeredAbility(..., true, ...)`).
fn return_to_hand(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let message = format!("Return {} to its owner's hand?", log::object(game, target));
    if choose_use(game, d, cx.controller(), &message)? {
        cx.run(game, d, &[EffectDef::ReturnToHandTargetEffect]);
    }
    Some(())
}
