//! Nantuko Cultivator: "When Nantuko Cultivator enters the battlefield, you may discard any number of land cards.
//! Put that many +1/+1 counters on Nantuko Cultivator and draw that many cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NantukoCultivator.NantukoCultivatorEffect", apply)];

/// Lets the controller choose any number of land cards in hand to discard, then puts that many +1/+1 counters on
/// this permanent and draws that many cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let lands: Vec<ObjId> =
        game.player(you).hand.iter().copied().filter(|&c| game.has_type(c, CardType::Land)).collect();
    if lands.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &lands, &lands, 0, usize::MAX, &item_rule(game, cx.item))?;
    if chosen.is_empty() {
        return Some(());
    }
    let mut count = 0;
    for c in chosen {
        if game.obj(c).zone == Zone::Hand {
            discard_card(game, you, c);
            count += 1;
        }
    }
    if count > 0 {
        game.discarded_cards();
        if cx.source_on_battlefield(game) {
            add_counters_by(game, cx.source_id(), "+1/+1", count, Some(you));
        }
        draw(game, you, count as usize);
    }
    Some(())
}
