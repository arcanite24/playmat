//! Arna Kennerud, Skycaptain: "Whenever a modified creature you control attacks, double the number of each kind of
//! counter on it. Then for each nontoken permanent attached to it, create a token that's a copy of that permanent
//! attached to that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ArnaKennerudSkycaptain.ArnaKennerudSkycaptainTargetEffect", apply)];

/// Doubles each kind of counter on the attacking modified creature, then creates a token copy of each nontoken
/// permanent attached to it, entering attached to that creature.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(permanent) = cx.obj(0) else { return Some(()) };
    if game.obj(permanent).zone != Zone::Battlefield {
        return Some(());
    }
    let counters = game.obj(permanent).counters.clone();
    for (name, amount) in counters {
        if amount > 0 && game.obj(permanent).zone == Zone::Battlefield {
            add_counters_by(game, permanent, &name, amount, Some(you));
        }
    }
    if game.obj(permanent).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(permanent).zcc;
    let attachments: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).attached_to == Some((permanent, zcc)) && !game.obj(p).token)
        .collect();
    for att in attachments {
        if game.obj(att).zone != Zone::Battlefield {
            continue;
        }
        let def = game.obj(att).copiable();
        for _ in 0..token_copies(game, you, &def) {
            let token_def = made_token(game, you, def.clone());
            let id = game.create_obj(token_def, you, Zone::Library);
            let o = game.obj_mut(id);
            o.token = true;
            o.trigger_order = (1 << 32) + id.0 as u64;
            let still_there = game.obj(permanent).zone == Zone::Battlefield && game.obj(permanent).zcc == zcc;
            if still_there {
                game.attach_entering = Some((id, permanent, zcc));
            }
            enter_battlefield(game, d, id, you, false);
            if game.attach_entering.is_some_and(|(a, _, _)| a == id) {
                game.attach_entering = None;
            }
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
