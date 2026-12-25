//! Corrosive Ooze: "Whenever Corrosive Ooze blocks or becomes blocked by an equipped creature, destroy all
//! Equipment attached to that creature at end of combat."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CorrosiveOoze.CorrosiveOozeEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let ooze = cx.source;
    let mut others: Vec<(ObjId, u32)> = Vec::new();
    for &(blocker, attacker) in &game.watch.blocks {
        if blocker == ooze {
            others.push(attacker);
        } else if attacker == ooze {
            others.push(blocker);
        }
    }
    let mut to_destroy: Vec<ObjId> = Vec::new();
    for (other, other_zcc) in others {
        let oo = game.obj(other);
        if oo.zone == Zone::Battlefield && oo.zcc == other_zcc {
            for &perm in game.battlefield.iter() {
                if game.attached(perm) == Some(other) && game.has_subtype(perm, "Equipment") {
                    to_destroy.push(perm);
                }
            }
        } else {
            let lki = oo.lki_attachments.clone();
            for (att, att_zcc) in lki {
                let ao = game.obj(att);
                if ao.zone == Zone::Battlefield && ao.zcc == att_zcc && game.has_subtype(att, "Equipment") {
                    to_destroy.push(att);
                }
            }
        }
    }
    to_destroy.sort();
    to_destroy.dedup();
    for eq in to_destroy {
        destroy(game, eq);
    }
    Some(())
}
