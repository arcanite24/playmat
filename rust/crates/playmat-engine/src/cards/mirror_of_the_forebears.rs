//! Mirror of the Forebears: "{1}: Until end of turn, Mirror of the Forebears becomes a copy of target creature you
//! control of the chosen type, except it's an artifact in addition to its other types."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MirrorOfTheForebears.MirrorOfTheForebearsCopyEffect", apply)];

/// Turns the source into a copy of the targeted permanent until end of turn, adding the Artifact card type.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let Some(of) = cx.obj(0) else {
        return Some(());
    };
    if !cx.source_on_battlefield(game) || game.obj(of).zone != Zone::Battlefield {
        return Some(());
    }
    let mut copy = (*game.obj(of).copiable()).clone();
    if !copy.types.contains(&CardType::Artifact) {
        copy.types.push(CardType::Artifact);
    }
    become_copy_until_end_of_turn(game, src, Arc::new(copy));
    Some(())
}
