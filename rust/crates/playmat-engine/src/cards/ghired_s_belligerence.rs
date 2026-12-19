//! Ghired's Belligerence: "Ghired's Belligerence deals X damage divided as you choose among any number of target
//! creatures. Whenever a creature dealt damage this way dies this turn, populate."

use super::*;
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[Handler::effect("GhiredsBelligerence.GhiredsBelligerenceEffect", apply)];

/// Deals divided damage to legal targets and sets a delayed trigger to populate whenever a creature dealt damage dies this turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let turn = game.turn;
    let chosen = cx.item.targets.first().cloned().unwrap_or_default();
    let ok = cx.legal.first().cloned().unwrap_or_default();
    let mut damaged: Vec<(ObjId, u32)> = Vec::new();
    for (t, n) in chosen.iter().zip(cx.item.target_amounts.iter()) {
        if ok.contains(t) {
            let dealt = deal_damage(game, src, *t, *n, false);
            if dealt > 0 {
                if let Target::Obj(o) = t {
                    let zcc = game.obj(*o).zcc;
                    if !damaged.iter().any(|(id, z)| *id == *o && *z == zcc) {
                        damaged.push((*o, zcc));
                    }
                }
            }
        }
    }
    for (o, zcc) in damaged {
        let delayed = Delayed {
            rule: "Whenever a creature dealt damage this way dies this turn, populate.".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::PopulateEffect],
            source_zcc: cx.source.1,
            fixed: Vec::new(),
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        let item = StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) };
        game.when_dies.push((o, zcc, turn, false, item));
    }
    Some(())
}
