//! Elder Brain: "Whenever Elder Brain attacks a player, exile all cards from that player's hand, then they draw
//! that many cards. You may play lands and cast spells from among the exiled cards for as long as they remain
//! exiled. If you cast a spell this way, you may spend mana as though it were mana of any color to cast it."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "ElderBrain.ElderBrainTriggeredAbility",
        "new AttacksTriggeredAbility(new ElderBrainEffect(), false)",
        attacks_player,
    ),
    Handler::effect("ElderBrain.ElderBrainEffect", apply),
];

fn attacking_player(game: &Game, src: ObjId, src_zcc: u32) -> Option<Seat> {
    game.obj(src).attacking.or_else(|| {
        game.watch
            .attacked_players
            .iter()
            .rev()
            .find(|(id, zcc, _)| *id == src && *zcc == src_zcc)
            .map(|&(_, _, seat)| seat)
    })
}

fn attacks_player(game: &Game, item: &StackItem) -> bool {
    let zcc = game.obj(item.card).zcc;
    attacking_player(game, item.card, zcc).is_some()
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(defender) = attacking_player(game, cx.source.0, cx.source.1) else {
        return Some(());
    };
    let hand: Vec<ObjId> = game.player(defender).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let count = hand.len();
    for card in &hand {
        game.move_to(*card, Zone::Exile);
    }
    draw(game, defender, count);
    for card in hand {
        if game.obj(card).zone == Zone::Exile {
            let o = game.obj_mut(card);
            o.may_play = Some((you, u32::MAX));
            o.may_play_end_step = false;
            o.may_play_while = None;
            o.any_mana = true;
            o.cast_only = false;
        }
    }
    Some(())
}
