//! Fulgent Distraction: "Choose two target creatures. Tap those creatures, then unattach all Equipment
//! from them."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FulgentDistraction.FulgentDistractionEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let perms: Vec<ObjId> = cx.objs(0).into_iter().filter(|o| game.obj(*o).zone == Zone::Battlefield).collect();
    if perms.is_empty() {
        return Some(());
    }
    for &p in &perms {
        tap(game, p);
    }
    let mut unattached = false;
    for &p in &perms {
        let equip_ids: Vec<ObjId> = game.attachments(p).filter(|a| game.has_subtype(*a, "Equipment")).collect();
        for a in equip_ids {
            game.obj_mut(a).attached_to = None;
            unattached = true;
        }
    }
    if unattached {
        refresh_becomes(game);
    }
    Some(())
}
