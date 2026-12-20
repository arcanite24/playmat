//! Contempt: "When enchanted creature attacks, return it and Contempt to their owners' hands at end of combat."

use super::*;
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[Handler::effect("Contempt.ContemptEffect", apply)];

/// Creates an end-of-combat delayed trigger returning this Aura and the creature it was enchanting to their owners'
/// hands.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, src_zcc) = cx.source;
    let src_obj = game.obj(src);
    let attached = if src_obj.zcc == src_zcc {
        src_obj.attached_to
    } else {
        src_obj.lki_attached_to
    };
    let mut fixed = Vec::new();
    if src_obj.zone == Zone::Battlefield && src_obj.zcc == src_zcc {
        fixed.push((src, src_zcc));
    }
    let mut rule = format!("At end of combat, return {} to its owner's hand.", log::object(game, src));
    if let Some((att, att_zcc)) = attached {
        if game.obj(att).zone == Zone::Battlefield && game.obj(att).zcc == att_zcc {
            if att != src {
                fixed.push((att, att_zcc));
            }
            let att_name = game.obj(att).def.name.clone();
            rule = format!("At end of combat, return {{this}} to its owner's hand. Return {att_name} to owner's hand.");
        }
    }
    if fixed.is_empty() {
        return Some(());
    }
    let delayed = Delayed {
        rule,
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ReturnToHandTargetEffect],
        source_zcc: src_zcc,
        fixed,
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_end_of_combat.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    Some(())
}
