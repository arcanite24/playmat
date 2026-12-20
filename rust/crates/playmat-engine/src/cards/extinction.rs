//! Extinction: "Destroy all creatures of the creature type of your choice."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Extinction.ExtinctionEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let q = Query::Choice { message: "Choose a creature type".into(), choices: Vec::new() };
    let chosen = loop {
        match ask(game, d, controller, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if log::kept(game) {
        log::inform(game, format!("{} chosen type: {}", log::object(game, cx.source_id()), chosen));
    }
    let targets: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.has_type(p, CardType::Creature) && game.has_subtype(p, &chosen))
        .collect();
    for creature in targets {
        destroy_with(game, creature, false);
    }
    Some(())
}
