//! Shattered Ego: "Enchant creature. Enchanted creature gets -3/-0. {3}{U}{U}: Put enchanted creature into its
//! owner's library third from the top."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ShatteredEgo.ShatteredEgoEffect", apply)];

/// Puts the permanent enchanted by this Aura into its owner's library third from the top (or bottom if fewer than
/// two cards are in that library).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((perm, zcc)) = game.obj(cx.source_id()).attached_to else {
        return Some(());
    };
    if game.obj(perm).zone != Zone::Battlefield || game.obj(perm).zcc != zcc {
        return Some(());
    }
    let owner = game.obj(perm).owner;
    let size = game.player(owner).library.len();
    game.move_to(perm, Zone::Library);
    if game.obj(perm).zone != Zone::Library {
        return Some(());
    }
    let lib = &mut game.player_mut(owner).library;
    lib.retain(|x| *x != perm);
    if size + 1 < 3 {
        lib.push(perm);
    } else {
        lib.insert(2, perm);
    }
    Some(())
}
