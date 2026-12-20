//! Robber of the Rich: "Reach, haste. Whenever Robber of the Rich attacks, if defending player has more cards in hand
//! than you, exile the top card of their library. During any turn you attacked with a Rogue, you may cast that card
//! and you may spend mana as though it were mana of any color to cast that spell."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("RobberOfTheRich.RobberOfTheRichAttacksCondition", defending_has_more_cards),
    Handler::effect("RobberOfTheRich.RobberOfTheRichEffect", apply),
];

/// Intervening-if condition: the player Robber of the Rich is attacking has more cards in hand than you.
fn defending_has_more_cards(game: &Game, you: Seat, source: ObjId) -> bool {
    let Some(defending) = game.obj(source).attacking else { return false };
    game.player(you).hand.len() < game.player(defending).hand.len()
}

/// `RogueAttackedThisTurnCondition`: it is your turn and you attacked with a Rogue this turn.
fn rogue_attacked_this_turn(game: &Game, seat: Seat) -> bool {
    if game.active != Some(seat) {
        return false;
    }
    game.attacked_this_turn.iter().any(|(id, zcc)| {
        let o = game.obj(*id);
        if o.zcc == *zcc {
            o.controller == seat && game.has_subtype(*id, "Rogue")
        } else {
            o.def.subtypes.iter().any(|s| s == "Rogue")
                || (o.def.all_creature_types && !crate::card::NON_CREATURE_TYPES.contains(&"Rogue"))
        }
    })
}

/// Exiles the top card of the defending player's library; if it is a nonland card, you may cast it from exile during
/// any turn you attacked with a Rogue, spending mana as though it were mana of any color.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(defending) = cx.player(0) else { return Some(()) };
    let Some(card) = game.player(defending).library.first().copied() else { return Some(()) };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    game.exiled_for_source.push((cx.source_id(), cx.source.1, card));
    if !game.obj(card).is(CardType::Land) {
        let o = game.obj_mut(card);
        o.may_play = Some((you, u32::MAX));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.may_play_if = Some(rogue_attacked_this_turn);
        o.cast_only = true;
        o.any_mana = true;
    }
    Some(())
}
