//! Mishra's War Machine: "At the beginning of your upkeep, Mishra's War Machine deals 3 damage to you unless you
//! discard a card. If Mishra's War Machine deals damage to you this way, tap it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MishrasWarMachine.MishrasWarMachineEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if !game.player(you).hand.is_empty() && choose_use(game, d, you, "Discard a card to prevent the damage?")? {
        let discarded = discard(game, d, you, 1);
        if d.stopped() {
            return None;
        }
        if !discarded.is_empty() {
            return Some(());
        }
    }
    let dealt = deal_damage(game, src, Target::Player(you), 3, false);
    if dealt > 0 && game.obj(src).zone == Zone::Battlefield {
        tap(game, src);
    }
    Some(())
}
