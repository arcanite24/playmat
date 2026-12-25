//! Sengir Nosferatu token ability: "{1}{B}, Sacrifice this creature: Return an exiled card named Sengir Nosferatu to
//! the battlefield under its owner's control."

use super::*;
use crate::card::{Filter, Pred, TargetDef};

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SengirNosferatu.ReturnSengirNosferatuEffect", apply),
    Handler::effect("SengirNosferatuBatToken.ReturnSengirNosferatuEffect", apply),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let filter = Filter::of(vec![Pred::Name { n: "Sengir Nosferatu".into() }]);
    let def = TargetDef::TargetCardInExile { filter, min: 1, max: 1 };
    let rule = item_rule(game, cx.item);
    let chosen = choose_target(game, d, you, &def, Some(cx.source_id()), &rule, false);
    if d.stopped() {
        return None;
    }
    if let Some(Target::Obj(card)) = chosen.and_then(|mut v| v.drain(..).next()) {
        let owner = game.obj(card).owner;
        enter_battlefield(game, d, card, owner, false);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
