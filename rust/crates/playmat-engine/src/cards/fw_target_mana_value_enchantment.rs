//! `TargetManaValue.ENCHANTMENT`: mana value of the effect's first target permanent, or its last known
//! information if it has left the battlefield (`getFirstTargetPermanentOrLKI`).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("TargetManaValue.ENCHANTMENT", calc)];

fn calc(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some(item) = game.resolving_item.as_ref() else {
        return 0;
    };
    let Some(Target::Obj(o)) = item.targets.first().and_then(|ts| ts.first()).copied() else {
        return 0;
    };
    let zcc = item.target_zcc.first().and_then(|zs| zs.first()).copied();
    let p = game.obj(o);
    let def = if p.zone == Zone::Battlefield && zcc.is_none_or(|z| z == p.zcc) {
        &p.def
    } else {
        p.lki_def.as_ref().unwrap_or(&p.def)
    };
    def.mana_value() as i32
}
