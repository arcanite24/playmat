//! Tempt with Glory: "Tempting offer - Put a +1/+1 counter on each creature you control. Each opponent may put a
//! +1/+1 counter on each creature they control. For each opponent who does, put a +1/+1 counter on each creature you
//! control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TemptWithGlory.TemptWithGloryEffect", apply)];

/// Puts a +1/+1 counter on each creature you control, offers each opponent the same, then puts that many additional
/// +1/+1 counters on each creature you control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    add_counters_to_creatures(game, you, 1);
    let mut accepted = 0i32;
    for opp in game.opponents_of(you) {
        if choose_use(game, d, opp, "Put a +1/+1 counter on each creature you control?")? {
            accepted += 1;
            add_counters_to_creatures(game, opp, 1);
        }
    }
    if accepted > 0 {
        add_counters_to_creatures(game, you, accepted);
    }
    Some(())
}

/// Puts `amount` +1/+1 counters on each creature controlled by `seat`.
fn add_counters_to_creatures(game: &mut Game, seat: Seat, amount: i32) {
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == seat && game.has_type(id, CardType::Creature))
        .collect();
    for id in creatures {
        add_counters_by(game, id, "+1/+1", amount, Some(seat));
    }
}
