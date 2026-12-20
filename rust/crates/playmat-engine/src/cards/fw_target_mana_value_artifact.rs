//! `TargetManaValue.ARTIFACT`: the mana value of the resolving spell or ability's first target permanent or its LKI.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("TargetManaValue.ARTIFACT", target_mana_value)];

fn target_mana_value(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some(Target::Obj(id)) =
        game.resolving_item.as_ref().and_then(|item| item.targets.first()?.first().copied())
    else {
        return 0;
    };
    let o = game.obj(id);
    let def = if o.zone == Zone::Battlefield {
        &o.def
    } else {
        o.lki_def.as_ref().unwrap_or(&o.def)
    };
    def.mana_value() as i32
}
