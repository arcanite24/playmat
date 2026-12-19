//! Faith's Reward: "Return to the battlefield all permanent cards in your graveyard that were put there from the
//! battlefield this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FaithsReward.FaithsRewardEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let cards: Vec<ObjId> = game
        .player(controller)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| {
            let o = game.obj(c);
            o.def.is_permanent_card()
                && game
                    .watch
                    .to_graveyard
                    .iter()
                    .any(|&(id, zcc, from_bf)| from_bf && id == c && zcc == o.zcc)
        })
        .collect();
    if !cards.is_empty() && !put_cards(game, d, controller, &cards, crate::card::PutCards::Battlefield) {
        return None;
    }
    Some(())
}
