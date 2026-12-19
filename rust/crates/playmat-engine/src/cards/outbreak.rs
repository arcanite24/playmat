//! Outbreak: "Choose a creature type. All creatures of that type get -1/-1 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Outbreak.OutbreakEffect", apply)];

/// Chooses a creature type and gives all creatures of that type -1/-1 until end of turn.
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
        .filter(|&o| !game.obj(o).phased_out && game.has_type(o, CardType::Creature) && game.has_subtype(o, &chosen))
        .collect();
    for c in creatures {
        boost(game, c, -1, -1, Duration::EndOfTurn);
    }
    Some(())
}
