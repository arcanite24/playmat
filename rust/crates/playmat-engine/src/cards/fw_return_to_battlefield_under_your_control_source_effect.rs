//! `ReturnToBattlefieldUnderYourControlSourceEffect`: "return that card to the battlefield under your control"
//! when the source card is still in the exile zone created for the ability's source object and stack-moment ZCC.
//! (Deadeye Navigator)

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ReturnToBattlefieldUnderYourControlSourceEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    if game.obj(src).token || game.obj(src).zone != Zone::Exile {
        return Some(());
    }
    let in_exile_zone = game.obj(src).exiled_with == Some((src, zcc))
        || game.exiled_for_source.iter().any(|&(s, z, c)| s == src && z == zcc && c == src);
    if in_exile_zone {
        game.obj_mut(src).face_down = false;
        put_onto_battlefield(game, d, src, cx.controller());
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
