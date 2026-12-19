//! Metathran Aerostat: "Flying. {X}{U}: You may put a creature card with mana value X from your hand onto the
//! battlefield. If you do, return Metathran Aerostat to its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MetathranAerostat.MetathranAerostatEffect", apply)];

/// Lets the controller put a creature card with mana value X from their hand onto the battlefield. If they do,
/// returns Metathran Aerostat to its owner's hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let x = cx.item.x;
    let prompt = format!("Put a creature card with mana value {x} from your hand onto the battlefield?");
    if !choose_use(game, d, you, &prompt)? {
        return Some(());
    }
    let hand = game.player(you).hand.clone();
    let eligible: Vec<ObjId> = hand
        .iter()
        .copied()
        .filter(|&c| game.has_type(c, CardType::Creature) && (game.obj(c).def.mana_value() as i32) == x)
        .collect();
    if eligible.is_empty() {
        return Some(());
    }
    let msg = format!("a creature with mana value {x}");
    let Some(&card) = choose_cards(game, d, you, &hand, &eligible, 0, 1, &msg)?.first() else {
        return Some(());
    };
    put_onto_battlefield(game, d, card, you);
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone == Zone::Battlefield && cx.source_on_battlefield(game) {
        game.move_to(cx.source_id(), Zone::Hand);
    }
    Some(())
}
