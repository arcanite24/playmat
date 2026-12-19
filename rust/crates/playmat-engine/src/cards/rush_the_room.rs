//! Rush the Room: "Target creature gets +1/+0 and gains first strike until end of turn. If it's a Goblin or Orc, it
//! also gains haste until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RushTheRoom.RushTheRoomEffect", apply)];

/// Grants haste until end of turn to the targeted creature if it is a Goblin or Orc.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(o) = cx.obj(0) else { return Some(()) };
    if game.obj(o).zone == Zone::Battlefield && (game.has_subtype(o, "Goblin") || game.has_subtype(o, "Orc")) {
        grant(game, o, &AbilityDef::HasteAbility);
    }
    Some(())
}
