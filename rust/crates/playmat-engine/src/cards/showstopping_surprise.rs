//! Showstopping Surprise: "Choose target creature you control. Turn it face up if it's face down.
//! Then it deals damage equal to its power to each other creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ShowstoppingSurprise.ShowstoppingSurpriseEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(p) = cx.obj(0) else { return Some(()) };
    if game.obj(p).zone != Zone::Battlefield {
        return Some(());
    }
    if game.obj(p).face_down {
        turn_face_up_by(game, p, false, you);
    }
    let power = game.power_toughness(p).0;
    if power < 1 {
        return Some(());
    }
    let others: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| *o != p && game.has_type(*o, CardType::Creature))
        .collect();
    for c in others {
        deal_damage(game, p, Target::Obj(c), power, false);
    }
    Some(())
}
