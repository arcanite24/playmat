//! Stern Judge: "{T}: Each player loses 1 life for each Swamp they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SternJudge.SternJudgeEffect", apply)];

/// Each player in turn order starting with the controller loses 1 life for each Swamp they control.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let n = game.seats();
    for offset in 0..n {
        let p = (you + offset) % n;
        if game.player(p).lost {
            continue;
        }
        let swamps = game
            .battlefield
            .iter()
            .filter(|&&id| game.obj(id).controller == p && game.has_subtype(id, "Swamp"))
            .count() as i32;
        if swamps > 0 {
            lose_life_by(game, p, swamps, Some(src), false);
        }
    }
    Some(())
}
