//! Elderscale Wurm: "When Elderscale Wurm enters, if your life total is less than 7, your life total becomes 7."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ElderscaleWurm.ElderscaleWurmSetLifeEffect", apply),
    Handler::replacement(
        "ElderscaleWurm.ElderscaleWurmReplacementEffect",
        &[EventType::DamageCausesLifeLoss],
        rep_applies,
        rep_replace,
    ),
];

/// Raises the controller's life total to 7 if it is currently less than 7.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let life = game.player(you).life;
    if life < 7 {
        gain_life(game, you, 7 - life);
    }
    Some(())
}

fn rep_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.kind != EventType::DamageCausesLifeLoss || ev.player != cx.controller {
        return false;
    }
    let life = game.player(cx.controller).life;
    life >= 7 && life - ev.amount < 7
}

fn rep_replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let life = game.player(cx.controller).life;
    ev.amount = (life - 7).max(0);
    false
}
