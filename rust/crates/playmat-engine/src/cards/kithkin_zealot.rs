//! Kithkin Zealot: "When Kithkin Zealot enters, you gain 1 life for each black and/or red permanent target opponent
//! controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KithkinZealot.KithkinZealotEffect", apply)];

/// Gains 1 life for each black and/or red permanent the targeted opponent controls.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opponent) = cx.player(0) else {
        return Some(());
    };
    let amount = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            game.obj(p).controller == opponent && {
                let colors = game.colors(p);
                colors.contains(&Color::B) || colors.contains(&Color::R)
            }
        })
        .count() as i32;
    gain_life(game, cx.controller(), amount);
    Some(())
}
