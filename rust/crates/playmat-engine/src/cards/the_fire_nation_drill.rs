//! The Fire Nation Drill: "When The Fire Nation Drill enters, you may tap it. When you do, destroy target creature
//! with power 4 or less."

use super::*;
use crate::card::{Cmp, Filter, Pred, TargetDef};

pub const HANDLERS: &[Handler] = &[Handler::effect("TheFireNationDrill.TheFireNationDrillEffect", apply)];

/// Offers to tap The Fire Nation Drill if it is still on the battlefield and untapped; if tapped, fires a reflexive
/// delayed trigger to destroy target creature with power 4 or less.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) || game.obj(src).tapped {
        return Some(());
    }
    let message = format!("Tap {}?", log::object(game, src));
    if !choose_use(game, d, you, &message)? {
        return Some(());
    }
    if !cx.source_on_battlefield(game) || game.obj(src).tapped {
        return Some(());
    }
    tap(game, src);
    let filter = Filter::of(vec![Pred::Type { t: CardType::Creature }, Pred::Power { cmp: Cmp::FewerThan, n: 5 }]);
    let target =
        TargetDef::TargetPermanent { filter, min: 1, max: 1, distribute: None, x_count: false, count: None };
    let delayed = Delayed {
        rule: "Destroy target creature with power 4 or less.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::DestroyTargetEffect],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![target],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    Some(())
}
