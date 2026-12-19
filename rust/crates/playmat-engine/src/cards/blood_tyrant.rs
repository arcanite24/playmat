//! Blood Tyrant: "At the beginning of your upkeep, each player loses 1 life. Put a +1/+1 counter on Blood Tyrant for
//! each 1 life lost this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BloodTyrant.BloodTyrantEffect", apply)];

/// Each living player in turn order starting with the controller loses 1 life, then Blood Tyrant gets a +1/+1 counter
/// for each player who lost life this way.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut counters = 0i32;
    for i in 0..game.seats() {
        let seat = (you + i) % game.seats();
        if game.player(seat).lost {
            continue;
        }
        let before = game.player(seat).life;
        lose_life(game, seat, 1);
        if game.player(seat).life < before {
            counters += 1;
        }
    }
    if counters > 0 && cx.source_on_battlefield(game) {
        add_counters_by(game, cx.source_id(), "+1/+1", counters, Some(you));
    }
    Some(())
}
