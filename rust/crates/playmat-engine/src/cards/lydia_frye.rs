//! Lydia Frye: "At the beginning of your end step, surveil X, where X is the number of tapped Assassins you control."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[Handler::effect("LydiaFrye.LydiaFryeEffect", apply)];

/// Surveils equal to the number of tapped Assassins the controller controls.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let count = game
        .battlefield
        .iter()
        .filter(|&&p| game.obj(p).controller == you && game.obj(p).tapped && game.has_subtype(p, "Assassin"))
        .count() as i32;
    if count > 0 {
        cx.run(game, d, &[EffectDef::SurveilEffect { amount: Amount::Fixed(count) }]);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
