//! Faces of the Past: "Whenever a creature dies, tap all untapped creatures that share a creature type with it or
//! untap all tapped creatures that share a creature type with it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FacesOfThePast.FacesOfThePastEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(died) = cx.obj(0) else { return Some(()) };
    let d_obj = game.obj(died);
    let seat = d_obj.controller;
    let died_name = d_obj.def.name.clone();
    let died_types: Vec<String> = match &d_obj.creature_types {
        Some(ts) => ts.clone(),
        None => d_obj.lki_def.as_ref().unwrap_or(&d_obj.def).subtypes.clone(),
    };
    let q = Query::YesNo {
        message: format!(
            "Tap all untapped creatures that share a creature type with {died_name}? (Otherwise, untaps all tapped)"
        ),
    };
    let tap_mode = loop {
        match ask(game, d, seat, &q) {
            Answer::Bool(b) => break b,
            Answer::Stop => return None,
            _ => {}
        }
    };
    let perms: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out
                && game.has_type(id, CardType::Creature)
                && o.tapped != tap_mode
                && died_types.iter().any(|st| game.has_subtype(id, st))
        })
        .collect();
    for id in perms {
        if tap_mode {
            tap(game, id);
        } else {
            untap(game.obj_mut(id));
        }
    }
    Some(())
}
