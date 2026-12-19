//! Reins of Power: "Untap all creatures you control and all creatures target opponent controls. You and that opponent
//! each gain control of all creatures the other controls until end of turn. Those creatures gain haste until end of
//! turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ReinsOfPower.ReinsOfPowerEffect", apply)];

/// Untaps all creatures controlled by you or the target opponent, swaps control of those creatures until end of turn,
/// and grants them haste until end of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let bf: Vec<ObjId> = game.battlefield.iter().copied().collect();
    let mut your_creatures = Vec::new();
    let mut opp_creatures = Vec::new();
    for id in bf {
        if game.obj(id).phased_out || !game.has_type(id, CardType::Creature) {
            continue;
        }
        let ctrl = game.obj(id).controller;
        if ctrl == you {
            untap_permanent(game, id);
            your_creatures.push(id);
        } else if ctrl == opp {
            untap_permanent(game, id);
            opp_creatures.push(id);
        }
    }
    for id in &your_creatures {
        if game.obj(*id).zone == Zone::Battlefield {
            let zcc = game.obj(*id).zcc;
            let before = game.obj(*id).controller;
            game.control_changes.push(crate::state::ControlChange {
                target: *id,
                zcc,
                to: opp,
                before,
                until: crate::state::ControlUntil::EndOfTurn,
            });
            if before != opp {
                set_controller(game, *id, opp);
            }
        }
    }
    for id in &opp_creatures {
        if game.obj(*id).zone == Zone::Battlefield {
            let zcc = game.obj(*id).zcc;
            let before = game.obj(*id).controller;
            game.control_changes.push(crate::state::ControlChange {
                target: *id,
                zcc,
                to: you,
                before,
                until: crate::state::ControlUntil::EndOfTurn,
            });
            if before != you {
                set_controller(game, *id, you);
            }
        }
    }
    refresh_control(game);
    let haste_targets: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            !game.obj(id).phased_out
                && game.has_type(id, CardType::Creature)
                && (game.obj(id).controller == you || game.obj(id).controller == opp)
        })
        .collect();
    for id in haste_targets {
        let zcc = game.obj(id).zcc;
        Arc::make_mut(&mut game.grants).push(Grant {
            target: id,
            zcc,
            ability: AbilityDef::HasteAbility,
            until_end_of_turn: true,
            until_turn_of: None,
        });
    }
    Some(())
}
