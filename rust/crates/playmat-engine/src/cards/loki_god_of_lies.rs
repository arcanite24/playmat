//! Loki, God of Lies: "Whenever you cast a spell that targets only a single creature, gain control of that creature
//! until end of turn. If it's your turn, untap that creature and it gains haste until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LokiGodOfLies.LokiGodOfLiesEffect", apply)];

/// Gains control of the creature targeted by the triggering spell until end of turn. If it is the controller's turn,
/// untaps it and grants it haste until end of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let spell = cx.item.cast_spell.or_else(|| {
        cx.item.targets.iter().flatten().find_map(|t| if let Target::Obj(o) = *t { Some(o) } else { None })
    });
    let Some(spell) = spell else { return Some(()) };
    let target_obj = game
        .stack
        .iter()
        .rev()
        .find(|s| s.card == spell)
        .and_then(|s| s.targets.iter().flatten().find_map(|t| if let Target::Obj(o) = *t { Some(o) } else { None }));
    let Some(perm) = target_obj else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let before = game.obj(perm).controller;
    let zcc = game.obj(perm).zcc;
    game.control_changes.push(crate::state::ControlChange {
        target: perm,
        zcc,
        to: you,
        before,
        until: crate::state::ControlUntil::EndOfTurn,
    });
    if before != you {
        set_controller(game, perm, you);
    }
    refresh_control(game);
    if game.active == Some(you) && game.obj(perm).zone == Zone::Battlefield {
        untap_permanent(game, perm);
        grant(game, perm, &AbilityDef::HasteAbility);
    }
    Some(())
}
