//! Soulstealer Axe: "Equipped creature has trample. Whenever equipped creature deals combat damage to a player, seek
//! a card with mana value equal to that damage. Equip {2}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SoulstealerAxe.SoulstealerAxeEffect", apply)];

/// Puts a random card with mana value equal to the damage dealt from the controller's library into their hand
/// without shuffling.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let damage = cx.item.x.max(0) as u32;
    let matches: Vec<ObjId> = game
        .player(you)
        .library
        .iter()
        .copied()
        .filter(|&id| game.obj(id).def.cost.mana_value() == damage)
        .collect();
    if matches.is_empty() {
        return Some(());
    }
    let idx = if matches.len() > 1 { game.rng.next_int_bound(matches.len() as i32) as usize } else { 0 };
    let card = matches[idx];
    game.move_to(card, Zone::Hand);
    Some(())
}
