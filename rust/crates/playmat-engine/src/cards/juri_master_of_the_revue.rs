//! Juri, Master of the Revue: "When Juri dies, it deals damage equal to its power to any target."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("JuriMasterOfTheRevue.JuriMasterOfTheRevueValue", dies_power)];

fn dies_power(game: &Game, _you: Seat, source: ObjId, _x: i32) -> i32 {
    game.resolving_item
        .as_ref()
        .and_then(|i| i.lki_power)
        .or_else(|| game.obj(source).power_lki)
        .unwrap_or_else(|| game.power_toughness(source).0)
}
