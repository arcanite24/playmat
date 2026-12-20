//! Cut the Tethers: "For each Spirit, return it to its owner's hand unless that player pays {3}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CutTheTethers.CutTheTethersEffect", apply)];

/// asks each Spirit's owner whether to pay {3} (paid by controller as in XMage), then bounces all unpaid Spirits
fn apply(game: &mut Game, d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let spirits: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| !game.obj(id).phased_out && game.has_subtype(id, "Spirit"))
        .collect();
    let mut to_hand = Vec::new();
    let cost = ManaCost { generic: 3, ..ManaCost::default() };
    for perm in spirits {
        if game.obj(perm).zone != Zone::Battlefield {
            continue;
        }
        let owner = game.obj(perm).owner;
        let message = format!("Pay {{3}} to keep {} on the battlefield?", game.obj(perm).name());
        let mut paid = false;
        if choose_use(game, d, owner, &message)? {
            let ctrl = game.obj(perm).controller;
            paid = pay_mana(game, d, ctrl, &cost);
            if d.stopped() {
                return None;
            }
        }
        if !paid {
            to_hand.push(perm);
        }
    }
    for perm in to_hand {
        if game.obj(perm).zone == Zone::Battlefield {
            game.move_to(perm, Zone::Hand);
        }
    }
    Some(())
}
