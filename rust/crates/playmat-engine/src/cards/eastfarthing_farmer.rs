//! Eastfarthing Farmer: "When Eastfarthing Farmer enters the battlefield, create a Food token. When you do, target
//! creature you control gets +1/+1 until end of turn for each Food you control."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("EastfarthingFarmer.EastfarthingFarmerEffect", apply).tokens(&["FoodToken"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(tok) = cx.tokens.first() else { return Some(()) };
    let before = game.objs.len();
    cx.create_tokens(game, d, tok, 1);
    if d.stopped() {
        return None;
    }
    if !game.objs.iter().skip(before).any(|o| o.token) {
        return Some(());
    }
    let food_filter = crate::card::Filter::of(vec![
        crate::card::Pred::Subtype { s: "Food".into() },
        crate::card::Pred::Controller { who: "you".into() },
    ]);
    let amount = crate::card::Amount::Of(crate::card::Value::Permanents { filter: food_filter });
    let creature_filter = crate::card::Filter::of(vec![
        crate::card::Pred::Type { t: CardType::Creature },
        crate::card::Pred::Controller { who: "you".into() },
    ]);
    let delayed = Delayed {
        rule: "target creature you control gets +1/+1 until end of turn for each Food you control.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::BoostTargetEffect {
            power: amount.clone(),
            toughness: amount,
            duration: crate::card::Duration::EndOfTurn,
        }],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![crate::card::TargetDef::TargetPermanent {
            filter: creature_filter,
            min: 1,
            max: 1,
            distribute: None,
            x_count: false,
            count: None,
        }],
        condition: None,
    };
    game.pending.push(StackItem {
        delayed: Some(Arc::new(delayed)),
        ..StackItem::spell(cx.source_id(), cx.controller())
    });
    Some(())
}
