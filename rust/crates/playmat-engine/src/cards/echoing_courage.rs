//! Echoing Courage: "Target creature and all other creatures with the same name as that creature get +2/+2 until end
//! of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EchoingCourage.EchoingCourageEffect", apply)];

/// Gives the targeted creature and all other creatures sharing its name (only itself if unnamed/face-down) +2/+2
/// until end of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let name = game.obj(target).name().to_string();
    let affected: Vec<ObjId> = if name.is_empty() {
        if game.has_type(target, CardType::Creature) { vec![target] } else { Vec::new() }
    } else {
        game.battlefield
            .iter()
            .copied()
            .filter(|&p| game.has_type(p, CardType::Creature) && game.obj(p).name() == name)
            .collect()
    };
    for p in affected {
        boost(game, p, 2, 2, Duration::EndOfTurn);
    }
    Some(())
}
