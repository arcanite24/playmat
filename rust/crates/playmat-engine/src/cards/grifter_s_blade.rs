//! Grifter's Blade: "Flash. As Grifter's Blade enters, choose a creature you control it could be attached to. If you
//! do, it enters attached to that creature. Equipped creature gets +1/+1. Equip {1}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GriftersBlade.GriftersBladeChooseCreatureEffect", apply)];

/// As Grifter's Blade enters the battlefield, lets its controller choose a creature they control and attaches it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            o != src
                && game.obj(o).controller == you
                && game.has_type(o, CardType::Creature)
                && !game.protected_from(o, src)
        })
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let rule = "choose a creature you control it could be attached to. If you do, it enters attached to that creature";
    let chosen = choose_cards(game, d, you, &creatures, &creatures, 1, 1, rule)?;
    if let Some(&creature) = chosen.first() {
        if game.obj(creature).zone == Zone::Battlefield {
            let zcc = game.obj(creature).zcc;
            game.attach_to(src, creature, zcc);
        }
    }
    Some(())
}
