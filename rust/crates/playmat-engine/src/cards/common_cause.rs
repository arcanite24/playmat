//! Common Cause: "Nonartifact creatures get +2/+2 as long as they all share a color."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::condition("CommonCause.AllColorCondition", all_share_color)];

fn all_share_color(game: &Game, _you: Seat, _source: ObjId) -> bool {
    let mut common: Vec<Color> = Color::ALL.to_vec();
    for &o in game.battlefield.iter() {
        let ob = game.obj(o);
        if ob.phased_out || !game.has_type(o, CardType::Creature) || game.has_type(o, CardType::Artifact) {
            continue;
        }
        let c = game.colors(o);
        common.retain(|col| c.contains(col));
        if common.is_empty() {
            return false;
        }
    }
    !common.is_empty()
}
