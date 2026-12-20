//! Riptide Chronologist: "{U}, Sacrifice Riptide Chronologist: Untap all creatures of the creature type of your
//! choice."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RiptideChronologist.RiptideChronologistEffect", apply)];

/// Chooses a creature type and untaps all creatures on the battlefield of that type.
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
        let line = format!("{} chosen type: {}", log::object(game, cx.source_id()), chosen);
        log::inform(game, line);
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.has_type(o, CardType::Creature) && game.has_subtype(o, &chosen))
        .collect();
    for creature in creatures {
        game.obj_mut(creature).tapped = false;
    }
    Some(())
}
