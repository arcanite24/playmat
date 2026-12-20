//! Kindred Dominance: "Choose a creature type. Destroy all creatures that aren't of the chosen type."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KindredDominance.KindredDominanceEffect", apply)];

/// Chooses a creature type and destroys all creatures that do not have that subtype.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let q = Query::Choice { message: "Choose a creature type".into(), choices: Vec::new() };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if log::kept(game) {
        let line = format!("{} has chosen {chosen}", log::player(you));
        log::inform(game, line);
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.has_type(o, CardType::Creature) && !game.has_subtype(o, &chosen))
        .collect();
    for c in creatures {
        if game.obj(c).zone == Zone::Battlefield {
            destroy(game, c);
        }
    }
    Some(())
}
