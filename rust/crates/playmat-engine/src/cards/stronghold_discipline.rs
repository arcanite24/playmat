//! Stronghold Discipline: "Each player loses 1 life for each creature they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StrongholdDiscipline.StrongholdDisciplineEffect", apply)];

/// Each living player in turn order starting from the controller loses 1 life for each creature they control.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    for k in 0..n {
        let p = (you + k) % n;
        if game.player(p).lost {
            continue;
        }
        let count = game
            .battlefield
            .iter()
            .filter(|&&id| game.obj(id).controller == p && game.has_type(id, CardType::Creature))
            .count() as i32;
        if count > 0 {
            lose_life(game, p, count);
        }
    }
    Some(())
}
