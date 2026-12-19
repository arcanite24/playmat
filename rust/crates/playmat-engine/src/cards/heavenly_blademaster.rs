//! Heavenly Blademaster: "When Heavenly Blademaster enters the battlefield, you may attach any number of Auras and
//! Equipment you control to it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HeavenlyBlademaster.HeavenlyBlademasterEffect", apply)];

/// Lets the controller choose any number of Auras and Equipment they control and attaches them to this permanent.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let src = cx.source_id();
    let zcc = game.obj(src).zcc;
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            let o = game.obj(p);
            o.controller == you
                && !o.phased_out
                && (game.has_subtype(p, "Aura") || game.has_subtype(p, "Equipment"))
        })
        .collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &possible, &possible, 0, usize::MAX, &rule)?;
    for att in chosen {
        if att != src && game.obj(att).zone == Zone::Battlefield && !game.protected_from(src, att) {
            game.attach_to(att, src, zcc);
        }
    }
    Some(())
}
