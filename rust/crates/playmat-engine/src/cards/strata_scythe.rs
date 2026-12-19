//! Strata Scythe: "Imprint - When Strata Scythe enters the battlefield, search your library for a land card, exile
//! it, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("StrataScythe.StrataScytheImprintEffect", apply).filters(&["new FilterLandCard()"]),
];

/// Searches the controller's library for a land card, exiles and imprints it on Strata Scythe if still on the
/// battlefield, then shuffles the library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let chosen = search_library(game, d, you, &cx.filters[0], 1, 1, src)?;
    if let Some(&card) = chosen.first() {
        let on_bf = cx.source_on_battlefield(game);
        game.move_to(card, Zone::Exile);
        if on_bf && game.obj(card).zone == Zone::Exile {
            game.obj_mut(card).exiled_with = Some((src, zcc));
            game.exiled_for_source.push((src, zcc, card));
            let name = game.obj(card).name().to_string();
            game.obj_mut(src).add_info("imprint", &format!("[Imprinted card - {name}]"));
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
