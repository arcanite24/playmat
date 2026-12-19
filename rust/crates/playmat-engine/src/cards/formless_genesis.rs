//! Formless Genesis: "Changeling. Create an X/X colorless Shapeshifter creature token with changeling and
//! deathtouch, where X is the number of land cards in your graveyard. Retrace."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FormlessGenesis.FormlessGenesisEffect", apply)
    .tokens(&["ShapeshifterDeathtouchToken"])];

/// Creates an X/X colorless Shapeshifter token with changeling and deathtouch, where X is the number of land cards
/// in the controller's graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(base) = cx.tokens.first() else { return Some(()) };
    let amount = game
        .player(you)
        .graveyard
        .iter()
        .filter(|c| game.obj(**c).def.is(CardType::Land))
        .count() as i32;
    let mut token = base.clone();
    token.power = amount;
    token.toughness = amount;
    cx.create_tokens(game, d, &token, 1);
    if d.stopped() {
        return None;
    }
    Some(())
}
