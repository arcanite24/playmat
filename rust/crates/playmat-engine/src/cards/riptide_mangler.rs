//! Riptide Mangler: "{1}{U}: Change Riptide Mangler's base power to target creature's power."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[Handler::effect("RiptideMangler.RiptideManglerEffect", apply)];

/// Sets the source permanent's base power indefinitely to the targeted creature's current power.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let power = game.power_toughness(target).0;
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let at = game.timestamp();
    game.base_pt_sets.push(crate::state::BasePtSet {
        id: src,
        zcc: cx.source.1,
        power: Some(Amount::Fixed(power)),
        toughness: None,
        source: src,
        controller: cx.controller(),
        x: cx.item.x,
        at,
        until_eot: false,
    });
    Some(())
}
