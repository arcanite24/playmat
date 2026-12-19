//! Faerie Artisans: "Whenever a nontoken creature enters under an opponent's control, create a token that's a copy of
//! that creature, except it's an artifact in addition to its other types. Then exile all other tokens created with
//! Faerie Artisans."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FaerieArtisans.FaerieArtisansEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let Some(target) = cx.obj(0).or(cx.item.entering) else { return Some(()) };
    let mark = format!("faerie_artisans:{}:{}", cx.source.0.0, cx.source.1);
    let old_tokens: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).token && game.obj(p).marks.contains(&mark))
        .collect();
    let made = token_copy_modified(game, d, target, controller, 1, &|def| {
        if !def.types.contains(&CardType::Artifact) {
            def.types.push(CardType::Artifact);
        }
    });
    if made.is_empty() {
        return Some(());
    }
    for &tok in &made {
        game.obj_mut(tok).marks.push(mark.clone());
    }
    for old in old_tokens {
        if !made.contains(&old) && game.obj(old).zone == Zone::Battlefield {
            game.move_to(old, Zone::Exile);
        }
    }
    Some(())
}
