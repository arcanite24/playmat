//! Become Anonymous: "Exile target nontoken creature you own and the top two cards of your library in a face-down
//! pile, shuffle that pile, then cloak those cards. They enter tapped."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BecomeAnonymous.BecomeAnonymousEffect", apply)];

/// Exiles the target nontoken creature you own and the top two cards of your library face down, shuffles the pile,
/// then cloaks those cards onto the battlefield tapped.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    let obj = game.obj(target);
    if obj.zone != Zone::Battlefield || obj.phased_out {
        return Some(());
    }
    let mut to_exile: Vec<ObjId> = game.player(you).library.iter().take(2).copied().collect();
    to_exile.push(target);
    let mut exiled = Vec::new();
    for c in to_exile {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile && !game.obj(c).token {
            game.obj_mut(c).exiled_face_down = true;
            exiled.push(c);
        }
    }
    if exiled.is_empty() {
        return Some(());
    }
    let made = manifest(game, d, you, &exiled, true);
    for id in made {
        game.obj_mut(id).tapped = true;
    }
    if d.stopped() {
        return None;
    }
    Some(())
}
