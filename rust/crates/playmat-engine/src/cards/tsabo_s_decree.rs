//! Tsabo's Decree: "Choose a creature type. Target player reveals their hand and discards all creature cards of
//! that type. Then destroy all creatures of that type that player controls. They can't be regenerated."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TsabosDecree.TsabosDecreeEffect", apply)];

/// Chooses a creature type, reveals target player's hand, discards all cards of that subtype from it, then destroys
/// all creatures of that type they control (they can't be regenerated).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_p) = cx.player(0) else {
        return Some(());
    };
    let q = Query::Choice { message: "Choose a creature type".into(), choices: Vec::new() };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {
                if d.stopped() {
                    return None;
                }
            }
        }
    };
    let src = cx.source_id();
    let src_zcc = game.obj(src).zcc;
    log::inform(game, format!("{} chosen type: {chosen}", log::object(game, src)));
    let hand = game.player(target_p).hand.clone();
    if !hand.is_empty() {
        let cards = hand.iter().map(|&c| (c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed { source: src, zcc: src_zcc, paren: false, cards });
    }
    let to_discard: Vec<ObjId> = hand.into_iter().filter(|&c| game.has_subtype(c, &chosen)).collect();
    if !to_discard.is_empty() {
        for c in to_discard {
            discard_card(game, target_p, c);
        }
        game.discarded_cards();
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&c| {
            game.obj(c).controller == target_p && game.has_type(c, CardType::Creature) && game.has_subtype(c, &chosen)
        })
        .collect();
    for c in creatures {
        destroy_with(game, c, false);
    }
    Some(())
}
