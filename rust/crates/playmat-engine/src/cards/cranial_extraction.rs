//! Cranial Extraction: "Choose a nonland card name. Search target player's graveyard, hand, and library for all
//! cards with that name and exile them. Then that player shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CranialExtraction.CranialExtractionEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(p) = cx.player(0) else { return Some(()) };
    let q = Query::Choice { message: "Choose a nonland card name".into(), choices: Vec::new() };
    let name = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    search_for_card_name_and_exile::search_and_exile_named(game, d, you, p, &name, usize::MAX, false)
}
