//! Twist Allegiance: "You and target opponent each gain control of all creatures the other controls until end of turn.
//! Untap those creatures. Those creatures gain haste until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TwistAllegiance.TwistAllegianceEffect", apply)];

/// Swaps control of all creatures controlled by you and the target opponent until end of turn, untaps them, and
/// grants them haste until end of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out
                && game.has_type(id, CardType::Creature)
                && (o.controller == you || o.controller == opp)
        })
        .collect();
    for id in creatures {
        if game.obj(id).zone != Zone::Battlefield {
            continue;
        }
        let before = game.obj(id).controller;
        let to = if before == you { opp } else { you };
        let zcc = game.obj(id).zcc;
        game.control_changes.push(crate::state::ControlChange {
            target: id,
            zcc,
            to,
            before,
            until: crate::state::ControlUntil::EndOfTurn,
        });
        if before != to {
            set_controller(game, id, to);
        }
        untap_permanent(game, id);
        let zcc = game.obj(id).zcc;
        Arc::make_mut(&mut game.grants).push(Grant {
            target: id,
            zcc,
            ability: AbilityDef::HasteAbility,
            until_end_of_turn: true,
            until_turn_of: None,
        });
    }
    refresh_control(game);
    Some(())
}
