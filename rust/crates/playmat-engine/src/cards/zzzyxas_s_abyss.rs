//! Zzzyxas's Abyss: "At the beginning of your upkeep, destroy all nonland permanents with the first name
//! alphabetically among nonland permanents."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ZzzyxassAbyss.ZzzyxassAbyssEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let mut names: Vec<String> = Vec::new();
    let nonlands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| !game.obj(id).phased_out && !game.has_type(id, CardType::Land))
        .collect();
    for &id in &nonlands {
        let name = game.obj(id).name();
        if !name.is_empty() {
            names.push(name.to_string());
        }
    }
    let Some(first) = names.into_iter().min() else {
        return Some(());
    };
    for id in nonlands {
        if game.obj(id).zone == Zone::Battlefield && game.obj(id).name() == first {
            destroy(game, id);
        }
    }
    Some(())
}
