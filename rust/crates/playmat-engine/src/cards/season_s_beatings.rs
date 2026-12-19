//! Season's Beatings: "Family gathering - Each creature target player controls deals damage equal to its power to
//! another random creature that player controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SeasonsBeatings.SeasonsBeatingsEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|p| game.obj(*p).controller == target_player && game.has_type(*p, CardType::Creature))
        .collect();
    if creatures.len() < 2 {
        return Some(());
    }
    let n = creatures.len() as i32;
    for (i, &c1) in creatures.iter().enumerate() {
        let mut other = game.rng.next_int_bound(n) as usize;
        while other == i {
            other = game.rng.next_int_bound(n) as usize;
        }
        let c2 = creatures[other];
        if game.obj(c1).zone == Zone::Battlefield && game.obj(c2).zone == Zone::Battlefield {
            let power = game.power_toughness(c1).0;
            deal_damage(game, c1, Target::Obj(c2), power, false);
        }
    }
    Some(())
}
