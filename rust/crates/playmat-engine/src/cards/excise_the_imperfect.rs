//! Excise the Imperfect: "Exile target nonland permanent. Its controller incubates X, where X is its mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ExciseTheImperfect.ExciseTheImperfectEffect", apply)
    .tokens(&["IncubatorToken"])];

/// Exiles the targeted nonland permanent, then has its controller incubate X where X is its mana value.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let ctrl = game.obj(target).controller;
    let mv = game.obj(target).def.mana_value() as i32;
    game.move_to(target, Zone::Exile);
    let e = EffectDef::IncubateEffect { amount: mv, token: cx.tokens[0].clone() };
    cx.run_as(game, d, &[e], ctrl);
    if d.stopped() {
        return None;
    }
    Some(())
}
