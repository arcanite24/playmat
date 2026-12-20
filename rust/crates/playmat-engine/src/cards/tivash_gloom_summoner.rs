//! Tivash, Gloom Summoner: "At the beginning of your end step, if you gained life this turn, you may pay X life, where
//! X is the amount of life you gained this turn. If you do, create an X/X black Demon creature token with flying."

use super::*;
use crate::card::{CostDef, TokenDef};

pub const HANDLERS: &[Handler] = &[Handler::effect("TivashGloomSummoner.TivashGloomSummonerEffect", apply)];

/// Offers paying life equal to the life gained this turn; if paid, creates an X/X black Demon token with flying.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let life_gained = game.player(you).life_gained;
    let cost = CostDef::PayLifeCost { amount: life_gained };
    if !can_pay_cost(game, you, src, &cost) {
        return Some(());
    }
    let msg = format!("Pay {life_gained} life?");
    if !choose_use(game, d, you, &msg)? {
        return Some(());
    }
    if !pay_cost(game, d, you, src, &cost) {
        return Some(());
    }
    let token = TokenDef {
        name: "Demon Token".into(),
        class: "mage.game.permanent.token.DemonFlyingToken".into(),
        types: vec![CardType::Creature],
        colors: vec![Color::B],
        subtypes: vec!["Demon".into()],
        power: life_gained,
        toughness: life_gained,
        abilities: vec![AbilityDef::FlyingAbility],
        ..Default::default()
    };
    cx.create_tokens(game, d, &token, 1);
    if d.stopped() {
        return None;
    }
    Some(())
}
