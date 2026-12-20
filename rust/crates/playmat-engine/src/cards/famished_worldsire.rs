//! Famished Worldsire: "When this creature enters, look at the top X cards of your library, where X is this
//! creature's power. Put any number of land cards from among them onto the battlefield tapped, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("FamishedWorldsire.FamishedWorldsireEffect", apply)];

/// Looks at the top X cards (`SourcePermanentPowerValue.NOT_NEGATIVE`), lets the controller choose any number of land
/// cards from among them, and puts them onto the battlefield tapped (the trailing shuffle is a separate effect).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let amount = source_power(game, cx.source_id());
    let top: Vec<ObjId> = game.player(you).library.iter().take(amount as usize).copied().collect();
    if top.is_empty() {
        return Some(());
    }
    let lands: Vec<ObjId> = top.iter().copied().filter(|c| game.has_type(*c, CardType::Land)).collect();
    if lands.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &top, &lands, 0, lands.len(), "to put onto the battlefield tapped")?;
    if !chosen.is_empty() {
        put_cards(game, d, you, &chosen, crate::card::PutCards::BattlefieldTapped);
    }
    Some(())
}
