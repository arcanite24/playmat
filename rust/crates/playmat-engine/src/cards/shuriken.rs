//! Shuriken: "Equipped creature has '{T}, Unattach Shuriken: Shuriken deals 2 damage to target creature. That
//! creature's controller gains control of Shuriken unless it was unattached from a Ninja.' Equip {2}."

use super::*;
use crate::state::{ControlChange, ControlUntil};

pub const HANDLERS: &[Handler] = &[Handler::effect("Shuriken.ShurikenEffect", apply)];

/// Deals 2 damage from Shuriken to the targeted creature, then gives that creature's controller control of Shuriken
/// unless the creature it was unattached from is a Ninja.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((equipment, equip_zcc)) = cx.item.attached_source else {
        return Some(());
    };
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let target_ctrl = game.obj(target).controller;
    deal_damage(game, equipment, Target::Obj(target), 2, false);
    let attached = cx.source_id();
    let attached_obj = game.obj(attached);
    let is_ninja = if attached_obj.zone == Zone::Battlefield && attached_obj.zcc == cx.source.1 {
        game.has_subtype(attached, "Ninja")
    } else {
        attached_obj.lki_def.as_ref().unwrap_or(&attached_obj.def).subtypes.iter().any(|s| s == "Ninja")
    };
    if is_ninja {
        return Some(());
    }
    let eq_obj = game.obj(equipment);
    if eq_obj.zone == Zone::Battlefield && eq_obj.zcc == equip_zcc {
        let before = eq_obj.controller;
        game.control_changes.push(ControlChange {
            target: equipment,
            zcc: equip_zcc,
            to: target_ctrl,
            before,
            until: ControlUntil::Forever,
        });
        set_controller(game, equipment, target_ctrl);
    }
    Some(())
}
