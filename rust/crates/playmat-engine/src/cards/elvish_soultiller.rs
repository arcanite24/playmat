//! Elvish Soultiller: "When Elvish Soultiller dies, choose a creature type. Shuffle all creature cards of that type
//! from your graveyard into your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ElvishSoultiller.ElvishSoultillerEffect", apply)];

/// Chooses a creature type, puts all creature cards of that type from your graveyard on top of your library, and
/// shuffles your library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let q = Query::Choice { message: "Choose a creature type".into(), choices: Vec::new() };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let cards: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|c| game.obj(*c).def.types.contains(&CardType::Creature) && game.has_subtype(*c, &chosen))
        .collect();
    for c in cards {
        to_library(game, c, true);
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
