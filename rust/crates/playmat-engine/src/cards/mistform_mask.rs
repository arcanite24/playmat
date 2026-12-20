//! Mistform Mask: "{1}: Enchanted creature becomes the creature type of your choice until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MistformMask.MistformMaskEffect", apply)];

/// Chooses a creature type and replaces the enchanted creature's creature types with it until end of turn (using LKI
/// if Mistform Mask left the battlefield).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = game.obj(cx.source_id());
    let attached = if src.zone == Zone::Battlefield { src.attached_to } else { src.lki_attached_to };
    let Some((target, _)) = attached else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let q = Query::Choice { message: "Choose a creature type".into(), choices: Vec::new() };
    let chosen = loop {
        match ask(game, d, cx.controller(), &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
    };
    let zcc = game.obj(target).zcc;
    if !game.creature_types_until_eot.iter().any(|(x, z, _)| *x == target && *z == zcc) {
        let prev = game.obj(target).creature_types.clone();
        game.creature_types_until_eot.push((target, zcc, prev));
    }
    game.obj_mut(target).creature_types = Some(vec![chosen]);
    Some(())
}
