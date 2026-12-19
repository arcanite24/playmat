//! Invasion of Gobakhan // Lightshield Array:
//! Front: "When Invasion of Gobakhan enters, look at target opponent's hand. You may exile a nonland card from it. For
//! as long as that card remains exiled, its owner may play it. A spell cast this way costs {2} more to cast."
//! Back: "At the beginning of your end step, put a +1/+1 counter on each creature that attacked this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("InvasionOfGobakhan.InvasionOfGobakhanEffect", exile_from_hand),
    Handler::effect("InvasionOfGobakhan.LightshieldArrayEffect", lightshield_counters),
];

/// Looks at target opponent's hand, optionally exiles a nonland card from it, and grants its owner permission to play
/// it from exile with a {2} tax on casting it as a spell.
fn exile_from_hand(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let hand = game.player(opp).hand.clone();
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
        if game.obj(c).zone == Zone::Exile {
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
    }
    Some(())
}

/// Puts a +1/+1 counter on each creature still on the battlefield that attacked this turn.
fn lightshield_counters(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    for (id, zcc) in game.attacked_this_turn.clone() {
        if game.obj(id).zone == Zone::Battlefield && game.obj(id).zcc == zcc {
            add_counters_by(game, id, "+1/+1", 1, Some(you));
        }
    }
    Some(())
}
