//! The Destruction of Praxis: "Strange new worlds: All creatures get -X/-X until end of turn, where X is the number
//! of differently named lands you control. If X is 6 or more, create two 2/1 red Klingon Warrior creature tokens
//! with haste."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TheDestructionOfPraxis.TheDestructionOfPraxisEffect", apply)
        .tokens(&["KlingonWarriorToken"]),
];

/// Counts distinct non-empty names among lands `you` control.
fn differently_named_lands(game: &Game, you: Seat) -> i32 {
    let mut names: Vec<&str> = game
        .battlefield
        .iter()
        .filter(|o| game.obj(**o).controller == you && game.has_type(**o, CardType::Land))
        .map(|o| game.obj(*o).name())
        .filter(|n| !n.is_empty())
        .collect();
    names.sort_unstable();
    names.dedup();
    names.len() as i32
}

/// Gives all creatures -X/-X until end of turn, where X is the number of differently named lands you control; if X
/// is 6 or more, creates two 2/1 red Klingon Warrior tokens with haste.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let amount = differently_named_lands(game, you);
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.has_type(o, CardType::Creature))
        .collect();
    for c in creatures {
        boost(game, c, -amount, -amount, Duration::EndOfTurn);
    }
    if amount >= 6 {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, 2);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
