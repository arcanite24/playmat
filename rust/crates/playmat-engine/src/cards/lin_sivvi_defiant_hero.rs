//! Lin Sivvi, Defiant Hero: "{X}, {T}: Search your library for a Rebel permanent card with mana value X or less, put it
//! onto the battlefield, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LinSivviDefiantHero.LinSivviDefiantHeroEffect", apply)];

/// Searches the controller's library for a Rebel permanent card with mana value X or less, puts it onto the battlefield,
/// and shuffles the library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let x = cx.item.x;
    let filter = Filter(vec![Pred::Subtype { s: "Rebel".into() }, Pred::PermanentCard, Pred::Mv { cmp: Cmp::OrLess, n: x }]);
    let found = search_library_cards(game, d, you, &filter, 0, 1, cx.source_id())?;
    if let Some(&card) = found.first() {
        enter_battlefield(game, d, card, you, false);
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
