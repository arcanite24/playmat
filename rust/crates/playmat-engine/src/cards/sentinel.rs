//! Sentinel: "{0}: Change Sentinel's base toughness to 1 plus the power of target creature blocking or blocked by
//! Sentinel. (This effect lasts indefinitely.)"

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[Handler::effect("Sentinel.SentinelEffect", apply)];

/// Sets Sentinel's base toughness indefinitely to 1 plus the targeted creature's power (or last known power).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let target = cx
        .obj(0)
        .or_else(|| cx.item.targets.first().and_then(|ts| ts.first()).and_then(|t| if let Target::Obj(o) = t { Some(*o) } else { None }));
    let Some(target) = target else { return Some(()) };
    let power = if game.obj(target).zone == Zone::Battlefield {
        game.power_toughness(target).0
    } else {
        match game.obj(target).power_lki {
            Some(p) => p,
            None => return Some(()),
        }
    };
    let new_toughness = power.saturating_add(1);
    let me = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let at = game.timestamp();
    game.base_pt_sets.push(crate::state::BasePtSet {
        id: me,
        zcc: cx.source.1,
        power: None,
        toughness: Some(Amount::Fixed(new_toughness)),
        source: me,
        controller: cx.controller(),
        x: cx.item.x,
        at,
        until_eot: false,
    });
    Some(())
}
