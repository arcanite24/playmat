//! Bond of Passion: "Gain control of target creature until end of turn. Untap that creature. It gains haste until
//! end of turn. Bond of Passion deals 2 damage to any other target."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BondOfPassion.BondOfPassionEffect", apply).effects(&[
    "new GainControlTargetEffect(Duration.EndOfTurn)",
    "new GainAbilityTargetEffect(HasteAbility.getInstance(), Duration.EndOfTurn)",
])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if let Some(o) = cx.obj(0) {
        if game.obj(o).zone == Zone::Battlefield {
            cx.run_on(game, d, &cx.effects[..1], vec![Target::Obj(o)]);
            if d.stopped() {
                return None;
            }
            if game.obj(o).zone == Zone::Battlefield {
                untap_permanent(game, o);
                cx.run_on(game, d, &cx.effects[1..2], vec![Target::Obj(o)]);
                if d.stopped() {
                    return None;
                }
            }
        }
    }
    if let Some(t) = cx.target(1) {
        deal_damage(game, cx.source_id(), t, 2, false);
    }
    Some(())
}
