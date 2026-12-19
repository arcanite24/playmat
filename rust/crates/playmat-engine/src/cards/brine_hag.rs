//! Brine Hag: "When Brine Hag dies, change the base power and toughness of all creatures that dealt damage to it this
//! turn to 0/2."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[Handler::effect("BrineHag.BrineHagEffect", apply)];

/// Sets the base power and toughness of every creature currently on the battlefield that dealt damage to Brine Hag
/// this turn to 0/2 (Duration.Custom).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    let mut hit: Vec<(ObjId, u32)> = Vec::new();
    for dmg in &game.watch.damage {
        if dmg.to == Target::Obj(src) && (dmg.to_zcc == zcc || dmg.to_zcc + 1 == zcc) {
            let s = dmg.source;
            if game.obj(s).zone == Zone::Battlefield
                && game.obj(s).zcc == dmg.source_zcc
                && game.has_type(s, CardType::Creature)
                && !hit.contains(&(s, dmg.source_zcc))
            {
                hit.push((s, dmg.source_zcc));
            }
        }
    }
    if hit.is_empty() {
        return Some(());
    }
    let at = game.timestamp();
    let you = cx.controller();
    for (id, id_zcc) in hit {
        game.base_pt_sets.push(crate::state::BasePtSet {
            id,
            zcc: id_zcc,
            power: Some(Amount::Fixed(0)),
            toughness: Some(Amount::Fixed(2)),
            source: src,
            controller: you,
            x: cx.item.x,
            at,
            until_eot: false,
        });
    }
    Some(())
}
