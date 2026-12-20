//! Mistform Wakecaster: "{2}{U}{U}, {T}: Choose a creature type. Each creature you control becomes that type until end
//! of turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("MistformWakecaster.BecomesChosenCreatureTypeControlledEffect", apply)];

/// Chooses a creature type and sets the creature types of each creature the controller controls to that type until
/// end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let q = Query::Choice { message: "Choose a creature type".into(), choices: Vec::new() };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
    };
    if log::kept(game) {
        let name = game.obj(src).name().to_string();
        log::inform(game, format!("{name}: {} has chosen {chosen}", log::player(you)));
    }
    if chosen.is_empty() {
        return Some(());
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == you && game.has_type(id, CardType::Creature))
        .collect();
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
