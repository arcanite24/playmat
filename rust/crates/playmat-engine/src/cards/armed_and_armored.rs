//! Armed and Armored: "Vehicles you control become artifact creatures until end of turn. Choose a Dwarf you control.
//! Attach any number of Equipment you control to it."
//! (`VehiclesBecomeArtifactCreatureEffect` is handled in `start_your_engines.rs`.)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ArmedAndArmored.ArmedAndArmoredEquipEffect", apply)];

/// If you control both a Dwarf and an Equipment, choose up to one Dwarf you control, then choose any number of
/// Equipment you control and attach them to that Dwarf.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let yours = |game: &Game, sub: &str| -> Vec<ObjId> {
        game.battlefield
            .iter()
            .copied()
            .filter(|o| game.obj(*o).controller == you && game.has_subtype(*o, sub))
            .collect()
    };
    let dwarves = yours(game, "Dwarf");
    let equipment = yours(game, "Equipment");
    if dwarves.is_empty() || equipment.is_empty() {
        return Some(());
    }
    let Some(&dwarf) = choose_cards_rounds(game, d, you, &dwarves, 0, 1)?.first() else {
        return Some(());
    };
    if game.obj(dwarf).zone != Zone::Battlefield {
        return Some(());
    }
    let chosen_eq = choose_cards_rounds(game, d, you, &equipment, 0, equipment.len())?;
    for eq in chosen_eq {
        if game.obj(eq).zone == Zone::Battlefield
            && eq != dwarf
            && game.attached(eq) != Some(dwarf)
            && !game.has_type(eq, CardType::Creature)
            && !game.protected_from(dwarf, eq)
        {
            let zcc = game.obj(dwarf).zcc;
            game.attach_to(eq, dwarf, zcc);
            if log::kept(game) {
                let line = format!("{} was attached to {}", log::object(game, eq), log::object(game, dwarf));
                log::inform(game, line);
            }
        }
    }
    Some(())
}
