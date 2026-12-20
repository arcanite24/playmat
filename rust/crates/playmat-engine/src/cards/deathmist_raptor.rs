//! Deathmist Raptor: "Deathtouch. Whenever a permanent you control is turned face up, you may return Deathmist Raptor
//! from your graveyard to the battlefield face up or face down. Megamorph {4}{G}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DeathmistRaptor.DeathmistRaptorEffect", apply)];

/// Returns this card from the graveyard to the battlefield face down or face up, matching
/// `DeathmistRaptorEffect.apply`.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    if game.obj(src).zone != Zone::Graveyard || game.obj(src).zcc != zcc {
        return Some(());
    }
    let msg = format!("Return {} face down to battlefield (otherwise face up)?", game.obj(src).name());
    let face_down = choose_use(game, d, you, &msg)?;
    if face_down {
        let full = game.obj(src).def.clone();
        let how = crate::card::FaceDown::Morph;
        let def = full.face_down(how);
        let o = game.obj_mut(src);
        o.face_up = Some(full);
        o.face_down = true;
        o.face_down_as = Some(how);
        o.def = Arc::new(def);
        enter_battlefield(game, d, src, you, false);
        if game.obj(src).zone != Zone::Battlefield {
            if let Some(full) = game.obj_mut(src).face_up.take() {
                let o = game.obj_mut(src);
                o.def = full;
                o.face_down = false;
                o.face_down_as = None;
            }
        }
    } else {
        enter_battlefield(game, d, src, you, false);
    }
    if d.stopped() {
        return None;
    }
    Some(())
}
