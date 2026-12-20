//! Open the Vaults: "Return all artifact and enchantment cards from all graveyards to the battlefield under their
//! owners' control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("OpenTheVaults.OpenTheVaultsEffect", apply)];

/// Collects all artifact and enchantment cards from all graveyards in turn order starting with the controller and
/// returns them to the battlefield under their owners' control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut cards: Vec<ObjId> = Vec::new();
    for offset in 0..seats {
        let p = (you + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        for c in game.player(p).graveyard.iter().copied() {
            if game.obj(c).is(CardType::Artifact) || game.obj(c).is(CardType::Enchantment) {
                cards.push(c);
            }
        }
    }
    if cards.is_empty() {
        return Some(());
    }
    game.entering_together = cards.clone();
    for &c in &cards {
        if game.obj(c).zone == Zone::Graveyard {
            let owner = game.obj(c).owner;
            enter_battlefield(game, d, c, owner, false);
            if d.stopped() {
                game.entering_together.clear();
                return None;
            }
        }
    }
    game.entering_together.clear();
    Some(())
}
