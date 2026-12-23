//! Iname, Death Aspect: "When Iname, Death Aspect enters the battlefield, you may search your library for any number
//! of Spirit cards, put them into your graveyard, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("InameDeathAspect.InameDeathAspectEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let filter = Filter::of(vec![Pred::Subtype { s: "Spirit".into() }]);
    let max = game.player(you).library.len();
    let found = search_library(game, d, you, &filter, 0, max, src)?;
    for card in found {
        game.move_to(card, Zone::Graveyard);
    }
    let mut lib = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut lib);
    game.player_mut(you).library = lib;
    Some(())
}
