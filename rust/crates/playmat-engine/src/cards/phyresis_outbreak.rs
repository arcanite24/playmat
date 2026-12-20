//! Phyresis Outbreak: "Each opponent gets a poison counter. Then each creature your opponents control gets -1/-1
//! until end of turn for each poison counter its controller has."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PhyresisOutbreak.PhyresisOutbreakEffect", apply)];

/// Gives each creature each opponent controls -1/-1 until end of turn for each poison counter that opponent has.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    for i in 1..game.seats() {
        let opp = (you + i) % game.seats();
        if game.player(opp).lost {
            continue;
        }
        let total_poison: i32 = game
            .player(opp)
            .counters
            .iter()
            .filter(|(k, _)| k == "poison")
            .map(|(_, n)| *n)
            .sum();
        if total_poison == 0 {
            continue;
        }
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&perm| game.obj(perm).controller == opp && game.has_type(perm, CardType::Creature))
            .collect();
        for c in creatures {
            boost(game, c, -total_poison, -total_poison, Duration::EndOfTurn);
        }
    }
    Some(())
}
