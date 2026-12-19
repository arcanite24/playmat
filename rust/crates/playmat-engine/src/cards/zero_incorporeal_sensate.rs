//! Zero, Incorporeal Sensate: "Lifelink. When Zero enters, look at target opponent's hand. You may exile a nonland
//! card from it. For as long as that card remains exiled, its owner may play it. A spell cast this way costs {2} more
//! to cast."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ZeroIncorporealSensate.ZeroIncorporealSensateEffect", apply),
];

/// Looks at the targeted opponent's hand, optionally exiles a nonland card from it, and allows its owner to play it
/// for as long as it remains exiled, with spells cast this way costing {2} more.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opponent) = cx.player(0) else { return Some(()) };
    let hand = game.player(opponent).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let src = cx.source_id();
    let look = crate::state::LookedAt { viewer: you, source: src, zcc: game.obj(src).zcc, bare: false, cards: hand.clone() };
    game.looked_at.push(look);
    let possible: Vec<ObjId> = hand.iter().copied().filter(|c| !game.has_type(*c, CardType::Land)).collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &hand, &possible, 0, 1, &rule)?;
    for c in chosen {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone != Zone::Exile {
            continue;
        }
        let owner = game.obj(c).owner;
        let o = game.obj_mut(c);
        o.may_play = Some((owner, u32::MAX));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.may_play_if = None;
        o.cast_only = false;
        o.any_mana = false;
        o.play_tax = 2;
    }
    Some(())
}
