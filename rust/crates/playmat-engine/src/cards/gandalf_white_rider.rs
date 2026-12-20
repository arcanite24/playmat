//! Gandalf, White Rider: "When Gandalf, White Rider dies, you may put it into its owner's library fifth from the top."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GandalfWhiteRider.GandalfWhiteRiderDyingEffect", apply)];

/// Puts Gandalf, White Rider from the graveyard into its owner's library fifth from the top (or on the bottom if the
/// library has fewer than four cards), verifying it is still the same graveyard card.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (id, zcc) = cx.source;
    if game.obj(id).zone != Zone::Graveyard || game.obj(id).zcc != zcc {
        return Some(());
    }
    let owner = game.obj(id).owner;
    let size = game.player(owner).library.len();
    game.move_to(id, Zone::Library);
    if game.obj(id).zone != Zone::Library {
        return Some(());
    }
    let lib = &mut game.player_mut(owner).library;
    lib.retain(|x| *x != id);
    if size + 1 < 5 {
        lib.push(id);
    } else {
        lib.insert(4, id);
    }
    if log::kept(game) {
        let line =
            format!("{} is put into {}'s library fifth from the top", log::object(game, id), log::player(owner));
        log::inform(game, line);
    }
    Some(())
}
