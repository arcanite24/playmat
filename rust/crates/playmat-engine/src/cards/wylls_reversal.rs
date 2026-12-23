//! Wyll's Reversal: "Choose target spell or ability with one or more targets. Roll a d20 and add the greatest
//! power among creatures you control.
//! 1-14 | You may choose new targets for that spell or ability.
//! 15+ | You may choose new targets for that spell or ability. Then copy it. You may choose new targets for the
//! copy." (`WyllsReversalPredicate`, `WyllsReversalEffect`)

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::predicate("WyllsReversal.WyllsReversalPredicate", has_targets),
    Handler::effect("WyllsReversal.WyllsReversalEffect", apply),
];

fn has_targets(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    game.stack
        .iter()
        .any(|s| s.card == id && s.targets.iter().any(|ts| !ts.is_empty()))
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_id) = cx.obj(0) else { return Some(()) };
    let Some(at) = game.stack.iter().rposition(|s| s.card == target_id) else {
        return Some(());
    };
    let greatest_power = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == you && game.has_type(id, CardType::Creature))
        .map(|id| game.power_toughness(id).0)
        .max()
        .unwrap_or(0);
    let result = roll_die(game, you, 20, cx.source_id()) + greatest_power;
    if result >= 1 && !choose_new_targets(game, d, at, you, false) {
        return None;
    }
    if result >= 15 {
        let mut copy = game.stack[at].clone();
        copy.controller = you;
        copy.ward_of = None;
        Arc::make_mut(&mut game.stack).push(copy);
        let top = game.stack.len() - 1;
        if !choose_new_targets(game, d, top, you, false) {
            return None;
        }
    }
    Some(())
}
