//! Bone Shaman: "{B}: Until end of turn, Bone Shaman gains \"Creatures dealt damage by this creature this turn
//! can't be regenerated this turn.\""

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::rule(
    "BoneShaman.BoneShamanEffect",
    Rule::CantRegenerate(cant_regenerate),
)];

fn cant_regenerate(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let zcc = game.obj(id).zcc;
    game.damaged_by_source.iter().any(|&(src, dmg, dz)| src == cx.source && dmg == id && dz == zcc)
}
