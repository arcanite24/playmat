//! Chainer, Dementia Master: "{B}{B}{B}, Pay 3 life: Put target creature card from a graveyard onto the battlefield
//! under your control. That creature is black and is a Nightmare in addition to its other creature types."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ChainerDementiaMaster.ChainerDementiaMasterEffect", apply)];

/// Returns target creature card from a graveyard onto the battlefield under the controller's control, makes it black,
/// and adds Nightmare to its creature types while it remains on the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    put_onto_battlefield(game, d, card, you);
    if game.obj(card).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(card).zcc;
    game.color_overrides.push((card, zcc, vec![Color::B], false, false));
    let all_types = game.obj(card).def.all_creature_types;
    if !all_types {
        let mut types: Vec<String> = {
            let o = game.obj(card);
            if let Some(existing) = &o.creature_types {
                existing.clone()
            } else {
                o.def
                    .subtypes
                    .iter()
                    .filter(|s| !crate::card::NON_CREATURE_TYPES.contains(&s.as_str()))
                    .cloned()
                    .collect()
            }
        };
        if !types.iter().any(|t| t == "Nightmare") {
            types.push("Nightmare".to_string());
        }
        game.obj_mut(card).creature_types = Some(types);
    }
    Some(())
}
