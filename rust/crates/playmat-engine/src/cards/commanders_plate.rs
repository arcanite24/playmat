//! Commander's Plate: "Equipped creature gets +3/+3 and has protection from each color that's not in your
//! commander's color identity."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "CommandersPlate.CommandersPlateEffect",
    affects,
    Layer::Ability(abilities),
)];

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.attached(cx.source) == Some(id) && !game.player(cx.controller).commanders.is_empty()
}

fn abilities(game: &Game, cx: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    let ci = game.player(cx.controller).color_identity;
    let mut out = Vec::new();
    for (k, c) in Color::ALL.into_iter().enumerate() {
        if !ci[k] {
            out.push(AbilityDef::ProtectionFromColorAbility { c });
        }
    }
    out
}
