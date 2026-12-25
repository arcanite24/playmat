//! Scythe of the Wretched: "Equipped creature gets +2/+2. Whenever a creature dealt damage by equipped creature this
//! turn dies, return that card to the battlefield under your control. Attach Scythe of the Wretched to that creature.
//! Equip {4}"

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ScytheOfTheWretched.ScytheOfTheWretchedReanimateEffect", apply)];

/// Returns the dying creature card from its graveyard to the battlefield under your control, then attaches this
/// Equipment to it while it is a creature on the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (eq, eq_zcc) = cx.source;
    let cards: Vec<ObjId> = cx.objs(0).into_iter().filter(|&c| game.obj(c).zone == Zone::Graveyard).collect();
    if cards.is_empty() {
        return Some(());
    }
    let mut returned = Vec::new();
    for card in cards {
        enter_battlefield(game, d, card, you, false);
        if d.stopped() {
            return None;
        }
        if game.obj(card).zone == Zone::Battlefield {
            returned.push(card);
        }
    }
    if game.obj(eq).zone == Zone::Battlefield && game.obj(eq).zcc == eq_zcc {
        for perm in returned {
            if game.obj(perm).zone == Zone::Battlefield && game.has_type(perm, CardType::Creature) {
                let zcc = game.obj(perm).zcc;
                game.attach_to(eq, perm, zcc);
                break;
            }
        }
    }
    Some(())
}
