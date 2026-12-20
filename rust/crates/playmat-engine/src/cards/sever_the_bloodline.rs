//! Sever the Bloodline: "Exile target creature and all other creatures with the same name as that creature.
//! Flashback {5}{B}{B}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SeverTheBloodline.SeverTheBloodlineEffect", apply)];

/// Exiles the targeted creature and every other creature sharing its name (only itself if face-down / empty name).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let name = game.obj(target).name().to_string();
    let to_exile: Vec<ObjId> = if name.is_empty() {
        vec![target]
    } else {
        game.battlefield
            .iter()
            .copied()
            .filter(|&p| game.has_type(p, CardType::Creature) && game.obj(p).name() == name)
            .collect()
    };
    for p in to_exile {
        if game.obj(p).zone == Zone::Battlefield {
            game.move_to(p, Zone::Exile);
        }
    }
    Some(())
}
