//! The Super Hero Civil War: "I: Gain control of up to two target creatures with total mana value 6 or less for as
//! long as this Saga remains on the battlefield. II: Creatures you control get +1/+1 and gain vigilance until end of
//! turn. III: Target creature you control fights up to one other target creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::target(
    "TheSuperHeroCivilWar.TheSuperHeroCivilWarTarget",
    "new TargetCreaturePermanent(0, 2)",
    can_target,
)];

/// `TheSuperHeroCivilWarTarget.canTarget`: the creatures already chosen (`game.chosen_before`) plus `id` have total
/// mana value 6 or less.
fn can_target(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let mut total = game.obj(id).def.mana_value();
    for t in &game.chosen_before {
        if let Target::Obj(o) = t {
            if *o != id {
                total += game.obj(*o).def.mana_value();
            }
        }
    }
    total <= 6
}
