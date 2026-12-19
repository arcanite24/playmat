//! Energy Tap: "Tap target untapped creature you control. If you do, add an amount of {C} equal to that creature's
//! mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EnergyTap.EnergyTapEffect", apply)];

/// Taps the target creature if it is still untapped on the battlefield, then adds colorless mana equal to its mana
/// value.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield || game.obj(creature).tapped {
        return Some(());
    }
    let mv = game.obj(creature).def.mana_value();
    tap(game, creature);
    game.player_mut(cx.controller()).mana_pool.colorless += mv;
    Some(())
}
