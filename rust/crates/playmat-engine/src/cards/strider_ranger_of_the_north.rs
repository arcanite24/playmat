//! Strider, Ranger of the North: "Landfall: Whenever a land you control enters, target creature gets +1/+1 until end
//! of turn. Then if that creature has power 4 or greater, it gains first strike until end of turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("StriderRangerOfTheNorth.StriderRangerOfTheNorthEffect", apply)];

/// If the targeted creature is still on the battlefield with power 4 or greater, grants it first strike until end of
/// turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    if game.power_toughness(perm).0 >= 4 {
        grant(game, perm, &AbilityDef::FirstStrikeAbility);
    }
    Some(())
}
