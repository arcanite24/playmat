//! Throne of Empires: "{1}, {T}: Create a 1/1 white Soldier creature token. Create five of those tokens instead if
//! you control artifacts named Crown of Empires and Scepter of Empires."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ThroneOfEmpires.ThroneOfEmpiresEffect", apply).tokens(&["SoldierToken"])];

/// Creates 1 white Soldier token, or 5 if you control Crown of Empires and Scepter of Empires.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut scepter = false;
    let mut crown = false;
    for &id in game.battlefield.iter() {
        if game.obj(id).controller != you {
            continue;
        }
        match game.obj(id).name() {
            "Scepter of Empires" => scepter = true,
            "Crown of Empires" => crown = true,
            _ => {}
        }
        if scepter && crown {
            break;
        }
    }
    let count = if scepter && crown { 5 } else { 1 };
    cx.create_tokens(game, d, &cx.tokens[0], count);
    Some(())
}
