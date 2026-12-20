//! `EntersBattlefieldUnderControlOfOpponentOfChoiceEffect` (Captive Audience, Xantcha, Sleeper Agent, Pendant of
//! Prosperity, Abby, Merciless Soldier): "enters the battlefield under the control of an opponent of your choice."
//! Note: `SetPlayerLifeSourceEffect` is already registered in `set_player_life_source_effect.rs`.

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("EntersBattlefieldUnderControlOfOpponentOfChoiceEffect", apply)];

/// Chooses an opponent (not targeting, always prompting even with one opponent) and gives them control of the
/// entering permanent for as long as it remains that permanent.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let o = cx.source_id();
    let rule = format!("choose an opponent for {}", log::object(game, o));
    let chosen = choose_target(game, d, you, &crate::card::TargetDef::TargetOpponent, Some(o), &rule, false);
    if d.stopped() {
        return None;
    }
    let Some(Target::Player(p)) = chosen.and_then(|c| c.first().copied()) else { return Some(()) };
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let before = game.obj(o).controller;
    let zcc = game.obj(o).zcc;
    game.control_changes.push(crate::state::ControlChange {
        target: o,
        zcc,
        to: p,
        before,
        until: crate::state::ControlUntil::Forever,
    });
    if before != p {
        set_controller(game, o, p);
    }
    refresh_control(game);
    if log::kept(game) {
        let line = format!(
            "{} enters the battlefield under the control of {}",
            log::object(game, o),
            log::player(p)
        );
        log::inform(game, line);
    }
    Some(())
}
