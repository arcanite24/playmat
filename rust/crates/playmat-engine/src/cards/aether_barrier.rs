//! Aether Barrier: "Whenever a player casts a creature spell, that player sacrifices a permanent unless they pay {1}."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("AetherBarrier.AetherBarrierEffect", apply)];

/// That player may pay {1}; if they don't, they sacrifice a permanent of their choice.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    let mut paid = false;
    if let Ok(cost) = ManaCost::parse("{1}") {
        if choose_use(game, d, player, "Pay {1}?")? {
            let before = game.clone();
            if pay_mana(game, d, player, &cost) {
                paid = true;
            } else {
                *game = before;
                if d.stopped() {
                    return None;
                }
            }
        }
    }
    if !paid {
        let perms: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| game.obj(o).controller == player)
            .collect();
        if !perms.is_empty() {
            let chosen = choose_cards(game, d, player, &perms, &perms, 1, 1, "permanent to sacrifice")?;
            for o in chosen {
                if game.obj(o).zone == Zone::Battlefield && game.obj(o).controller == player {
                    sacrifice(game, o);
                }
            }
        }
    }
    Some(())
}
