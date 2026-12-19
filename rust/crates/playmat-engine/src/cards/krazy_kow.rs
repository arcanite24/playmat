//! Krazy Kow: "At the beginning of your upkeep, roll a six-sided die. If you roll a 1, sacrifice Krazy Kow and it
//! deals 3 damage to each creature and each player."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KrazyKow.KrazyKowEffect", apply)];

/// Rolls a d6; on a 1, sacrifices Krazy Kow and deals 3 damage to each creature and each player.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let result = roll_die(game, cx.controller(), 6, src);
    if result == 1 {
        if cx.source_on_battlefield(game) {
            sacrifice(game, src);
        }
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| game.has_type(p, CardType::Creature))
            .collect();
        for p in creatures {
            deal_damage(game, src, Target::Obj(p), 3, false);
        }
        for seat in 0..game.seats() {
            deal_damage(game, src, Target::Player(seat), 3, false);
        }
    }
    Some(())
}
