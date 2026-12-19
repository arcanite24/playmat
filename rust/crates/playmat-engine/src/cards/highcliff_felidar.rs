//! Highcliff Felidar: "When Highcliff Felidar enters the battlefield, for each opponent, choose a creature with the
//! greatest power among creatures that player controls. Destroy those creatures."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HighcliffFelidar.HighcliffFelidarEffect", apply)];

/// For each opponent in turn order, chooses a creature with the greatest power among creatures that opponent
/// controls, then destroys all chosen creatures.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let rule = item_rule(game, cx.item);
    let mut to_destroy = Vec::new();
    for opp in game.opponents_of(you) {
        let creatures: Vec<(ObjId, i32)> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| {
                game.obj(p).controller == opp && !game.obj(p).phased_out && game.has_type(p, CardType::Creature)
            })
            .map(|p| (p, game.power_toughness(p).0))
            .collect();
        let Some(max_power) = creatures.iter().map(|&(_, pow)| pow).max() else {
            continue;
        };
        let biggest: Vec<ObjId> =
            creatures.into_iter().filter(|&(_, pow)| pow == max_power).map(|(p, _)| p).collect();
        let chosen = choose_cards(game, d, you, &biggest, &biggest, 1, 1, &rule)?;
        if let Some(&target) = chosen.first() {
            if !to_destroy.contains(&target) {
                to_destroy.push(target);
            }
        }
    }
    for creature in to_destroy {
        if game.obj(creature).zone == Zone::Battlefield {
            destroy(game, creature);
        }
    }
    Some(())
}
