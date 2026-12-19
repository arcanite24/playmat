//! Bifurcate: "Search your library for a permanent card with the same name as target nontoken creature, put that card
//! onto the battlefield, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Bifurcate.BifurcateEffect", apply)];

/// Searches the controller's library for a permanent card sharing the target nontoken creature's name, puts it onto
/// the battlefield, and shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(permanent) = cx.obj(0) else { return Some(()) };
    if game.obj(permanent).zone != Zone::Battlefield {
        return Some(());
    }
    let name = game.obj(permanent).name().to_string();
    let e = EffectDef::SearchLibraryEffect {
        filter: Filter(vec![Pred::PermanentCard, Pred::Name { n: name }]),
        min: 1,
        max: 1,
        to: crate::card::PutCards::Battlefield,
        optional: false,
        target_controller: false,
    };
    cx.run(game, d, &[e]);
    (!d.stopped()).then_some(())
}
