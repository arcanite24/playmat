//! Standardize: "Choose a creature type other than Wall. Each creature becomes that type until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Standardize.StandardizeEffect", apply)];

/// Chooses a creature type other than Wall and replaces the creature subtypes of every creature on the battlefield
/// with that type until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let q = Query::Choice { message: "Choose a creature type other than Wall".into(), choices: Vec::new() };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) if t != "Wall" => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if log::kept(game) {
        let line = format!("{}: {} has chosen {}", log::object(game, src), log::player(you), chosen);
        log::inform(game, line);
    }
    let creatures: Vec<ObjId> =
        game.battlefield.iter().copied().filter(|&id| game.has_type(id, CardType::Creature)).collect();
    for id in creatures {
        let zcc = game.obj(id).zcc;
        if !game.creature_types_until_eot.iter().any(|(x, z, _)| *x == id && *z == zcc) {
            let prev = game.obj(id).creature_types.clone();
            game.creature_types_until_eot.push((id, zcc, prev));
        }
        game.obj_mut(id).creature_types = Some(vec![chosen.clone()]);
    }
    Some(())
}
