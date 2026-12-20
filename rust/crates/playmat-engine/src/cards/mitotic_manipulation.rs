//! Mitotic Manipulation: "Look at the top seven cards of your library. You may put one of those cards onto the
//! battlefield if it has the same name as a permanent. Put the rest on the bottom of your library in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MitoticManipulation.MitoticManipulationEffect", apply)];

/// Looks at the top seven cards of the controller's library, optionally puts one sharing a name with a permanent onto
/// the battlefield, and puts the rest on the bottom in any order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let names: Vec<String> = game.battlefield.iter().map(|&id| game.obj(id).name().to_string()).collect();
    let mut top: Vec<ObjId> = game.player(you).library.iter().copied().take(7).collect();
    if !top.is_empty() {
        game.looked_at.push(crate::state::LookedAt {
            viewer: you,
            source: cx.source_id(),
            zcc: cx.source.1,
            bare: false,
            cards: top.clone(),
        });
    }
    let matching: Vec<ObjId> = top
        .iter()
        .copied()
        .filter(|&c| {
            let n = game.obj(c).def.name.as_str();
            !n.is_empty() && names.iter().any(|p| p == n)
        })
        .collect();
    if !names.is_empty()
        && !top.is_empty()
        && !matching.is_empty()
        && choose_use(game, d, you, "Put a card on the battlefield?")?
    {
        game.set_card_prompt("Select card to put onto the battlefield", &top);
        let chosen = choose_cards(game, d, you, &top, &matching, 1, 1, "card to put onto the battlefield");
        game.card_prompt = None;
        if let Some(card) = chosen?.into_iter().next() {
            put_onto_battlefield(game, d, card, you);
            if d.stopped() {
                return None;
            }
            top.retain(|&c| c != card);
        }
    }
    if !put_on_library(game, d, you, &top, false, true) {
        return None;
    }
    Some(())
}
