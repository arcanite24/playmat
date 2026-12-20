//! Dizzying Gaze: "{R}: Enchanted creature deals 1 damage to target creature with flying."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DizzyingGaze.DizzyingGazeEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let src = game.obj(cx.source_id());
    let enchanted = if src.zone == Zone::Battlefield && src.zcc == cx.source.1 {
        game.attached(cx.source_id())
    } else {
        src.lki_attached_to.map(|(a, _)| a)
    };
    let Some(enchanted) = enchanted else { return Some(()) };
    deal_damage(game, enchanted, Target::Obj(creature), 1, false);
    Some(())
}
