//! Biorhythm: "Each player's life total becomes the number of creatures they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Biorhythm.BiorhythmEffect", apply)];

/// For each living player in turn order starting with the controller, adjusts life to equal the number of creatures
/// they control via `lose_life` or `gain_life`.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    for offset in 0..n {
        let p = (you + offset) % n;
        if game.player(p).lost {
            continue;
        }
        let creatures = game
            .battlefield
            .iter()
            .filter(|&&b| !game.obj(b).phased_out && game.obj(b).controller == p && game.has_type(b, CardType::Creature))
            .count() as i32;
        let diff = game.player(p).life - creatures;
        if diff > 0 {
            lose_life(game, p, diff);
        } else if diff < 0 {
            gain_life(game, p, -diff);
        }
    }
    Some(())
}
