//! Ebony Fly: "{4}: Roll a d6. Until end of turn, you may have Ebony Fly become an X/X Insect artifact creature with
//! flying, where X is the result."

use super::*;
use crate::card::TokenDef;

pub const HANDLERS: &[Handler] = &[Handler::effect("EbonyFly.EbonyFlyEffect", apply)];

/// Rolls a d6; if Ebony Fly is still on the battlefield, asks whether to make it an X/X Insect artifact creature with
/// flying until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let result = roll_die(game, you, 6, src);
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let msg = format!("Have {} become a {result}/{result} creature until end of turn?", game.obj(src).name());
    if !choose_use(game, d, you, &msg)? {
        return Some(());
    }
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let token = TokenDef {
        types: vec![CardType::Artifact, CardType::Creature],
        subtypes: vec!["Insect".into()],
        power: result,
        toughness: result,
        abilities: vec![AbilityDef::FlyingAbility],
        ..TokenDef::default()
    };
    let e = EffectDef::BecomesCreatureSourceEffect { token, retain: false, duration: Duration::EndOfTurn };
    cx.run_on(game, d, &[e], Vec::new());
    Some(())
}
