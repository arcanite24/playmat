//! Battlefield Improvisation: "Target creature gets +2/+2 until end of turn. If that creature is attacking, you may
//! attach any number of Equipment you control to it."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("BattlefieldImprovisation.BattlefieldImprovisationEquipEffect", apply)];

/// If the target creature is attacking, choose any number of Equipment you control and attach them to it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(attacker) = cx.obj(0) else { return Some(()) };
    let is_attacking = game.obj(attacker).attacking.is_some() || game.obj(attacker).attacking_pw.is_some();
    if game.obj(attacker).zone != Zone::Battlefield || !is_attacking {
        return Some(());
    }
    let equipment: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| game.obj(*o).controller == you && game.has_subtype(*o, "Equipment"))
        .collect();
    if equipment.is_empty() {
        return Some(());
    }
    let chosen = choose_cards_rounds(game, d, you, &equipment, 0, equipment.len())?;
    for eq in chosen {
        if game.obj(eq).zone == Zone::Battlefield
            && game.obj(attacker).zone == Zone::Battlefield
            && eq != attacker
            && game.attached(eq) != Some(attacker)
            && !game.has_type(eq, CardType::Creature)
            && !game.protected_from(attacker, eq)
        {
            let zcc = game.obj(attacker).zcc;
            game.attach_to(eq, attacker, zcc);
            if log::kept(game) {
                let line = format!("{} was attached to {}", log::object(game, eq), log::object(game, attacker));
                log::inform(game, line);
            }
        }
    }
    Some(())
}
