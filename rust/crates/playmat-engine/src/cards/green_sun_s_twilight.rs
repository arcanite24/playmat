//! Green Sun's Twilight: "Reveal the top X plus one cards of your library. Choose a creature card and/or a land card
//! from among them. Put those cards into your hand and the rest on the bottom of your library in a random order. If X
//! is 5 or more, instead put the chosen cards onto the battlefield or into your hand and the rest on the bottom of
//! your library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GreenSunsTwilight.GreenSunsTwilightEffect", apply)];

/// Reveals the top X+1 cards, chooses a creature and/or land card via `TargetCardAndOrCardInLibrary`, moves them to
/// the hand (or battlefield if X >= 5 and chosen), and puts the rest on the bottom in a random order
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let x = cx.item.x.max(0);
    let top: Vec<ObjId> = game.player(you).library.iter().take((x + 1) as usize).copied().collect();
    if !top.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc,
            paren: false,
            cards: top.iter().map(|c| (*c, Zone::Library)).collect(),
        });
    }
    let chosen = super::in_the_presence_of_ages::choose_creature_and_or_land(game, d, you, &top)?;
    if !chosen.is_empty() {
        let to = if x >= 5 {
            game.yes_no_buttons = Some(("Battlefield".into(), "Hand".into()));
            let picked = choose_use(game, d, you, "Put the chosen cards onto the battlefield or into your hand?");
            game.yes_no_buttons = None;
            if picked? { crate::card::PutCards::Battlefield } else { crate::card::PutCards::Hand }
        } else {
            crate::card::PutCards::Hand
        };
        if !put_cards(game, d, you, &chosen, to) {
            return None;
        }
    }
    let rest: Vec<ObjId> = top.into_iter().filter(|c| game.obj(*c).zone == Zone::Library).collect();
    put_on_library(game, d, you, &rest, false, false).then_some(())
}
