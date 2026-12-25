//! Nezumi Shortfang / Stabwhisker the Odious: "At the beginning of each opponent's upkeep, that player loses 1 life
//! for each card fewer than three in their hand."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("NezumiShortfang.StabwhiskerLoseLifeEffect", apply),
    Handler::condition("NezumiShortfang.CardsInTargetOpponentHandCondition", hand_empty),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opponent) = cx.player(0).or(game.active) else { return Some(()) };
    let lose = 3 - game.player(opponent).hand.len() as i32;
    if lose > 0 {
        lose_life_by(game, opponent, lose, Some(cx.source_id()), false);
    }
    Some(())
}

fn hand_empty(game: &Game, _you: Seat, _source: ObjId) -> bool {
    let Some(item) = game.resolving_item.as_ref().or_else(|| game.stack.last()) else {
        return false;
    };
    let Some(Target::Player(p)) = item.targets.first().and_then(|g| g.first()) else { return false };
    game.player(*p).hand.is_empty()
}
