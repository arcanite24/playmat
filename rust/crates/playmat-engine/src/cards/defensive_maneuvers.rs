//! Defensive Maneuvers: "Creatures of the creature type of your choice get +0/+4 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DefensiveManeuvers.DefensiveManeuversEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let q = Query::Choice { message: "Choose a creature type".into(), choices: Vec::new() };
    let chosen = loop {
        match ask(game, d, cx.controller(), &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
    };
    if chosen.is_empty() {
        return Some(());
    }
    let targets: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.has_type(o, CardType::Creature) && game.has_subtype(o, &chosen))
        .collect();
    for o in targets {
        boost(game, o, 0, 4, Duration::EndOfTurn);
    }
    Some(())
}
