//! Volatile Claws: "Until end of turn, creatures you control get +2/+0 and gain all creature types."

use super::gain_all_creature_types_attached_effect::CREATURE_TYPES;
use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "VolatileClaws.VolatileClawsEffect",
    affected,
    Layer::Type(all_creature_types),
)
.on_start(snapshot)];

/// Records every creature you control as Volatile Claws resolves.
fn snapshot(game: &mut Game, _: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let mut out = Vec::new();
    for &id in game.battlefield.iter() {
        let o = game.obj(id);
        if o.controller == cx.controller && game.has_type(id, CardType::Creature) {
            out.push((Target::Obj(id), o.zcc));
        }
    }
    Some(out)
}

/// Matches snapshot creatures still on the battlefield.
fn affected(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    o.zone == Zone::Battlefield
        && cx.targets.iter().any(|(t, zcc)| matches!(t, Target::Obj(obj) if *obj == id && o.zcc == *zcc))
}

/// Every creature subtype (`isAllCreatureTypes`).
fn all_creature_types(_: &Game, _: &StaticCx, _: ObjId) -> Vec<String> {
    CREATURE_TYPES.iter().map(|s| s.to_string()).collect()
}
