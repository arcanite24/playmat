//! And They Shall Know No Fear: "Choose a creature type. Creatures you control of the chosen type get +1/+0 and gain
//! indestructible until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AndTheyShallKnowNoFear.AndTheyShallKnowNoFearEffect", apply)];

/// Prompts for a creature type, informs players, and gives each creature you control of that type +1/+0 and
/// indestructible until end of turn.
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
        let line = format!("{} chooses {}", log::player(you), chosen);
        log::inform(game, line);
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).controller == you && game.has_type(o, CardType::Creature) && game.has_subtype(o, &chosen))
        .collect();
    for &o in &creatures {
        boost(game, o, 1, 0, Duration::EndOfTurn);
    }
    for &o in &creatures {
        grant(game, o, &AbilityDef::IndestructibleAbility);
    }
    Some(())
}
