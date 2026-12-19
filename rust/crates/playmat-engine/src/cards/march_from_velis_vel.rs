//! March from Velis Vel: "Choose a nonbasic land type. Each land you control of that type becomes a copy of target
//! creature you control until end of turn and gains haste until end of turn."

use super::*;
use crate::card::AbilityDef;

pub const HANDLERS: &[Handler] = &[Handler::effect("MarchFromVelisVel.MarchFromVelisVelEffect", apply)];

const NONBASIC_LAND_TYPES: &[&str] = &[
    "Cave",
    "Desert",
    "Dimension",
    "Gate",
    "Lair",
    "Locus",
    "Mine",
    "Planet",
    "Power-Plant",
    "Reef",
    "Sphere",
    "Tower",
    "Town",
    "Urza's",
];

/// Prompts for a nonbasic land type, then makes each active land you control of that type a copy of target creature
/// you control with haste until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let choices: Vec<String> = NONBASIC_LAND_TYPES.iter().map(|s| (*s).to_string()).collect();
    let q = Query::Choice { message: "Choose a nonbasic land type".into(), choices };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => {
                if let Some(&st) = NONBASIC_LAND_TYPES.iter().find(|&&s| s == t) {
                    break st;
                }
            }
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let lands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out
                && o.controller == you
                && game.has_type(id, CardType::Land)
                && game.has_subtype(id, chosen)
        })
        .collect();
    if lands.is_empty() {
        return Some(());
    }
    let copy = game.obj(target).copiable();
    for land in lands {
        if game.obj(land).zone != Zone::Battlefield {
            continue;
        }
        become_copy_until_end_of_turn(game, land, copy.clone());
        grant(game, land, &AbilityDef::HasteAbility);
    }
    Some(())
}
