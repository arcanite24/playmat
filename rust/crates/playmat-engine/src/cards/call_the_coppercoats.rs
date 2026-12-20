//! Call the Coppercoats: "Choose any number of target opponents. Create X 1/1 white Human Soldier creature tokens,
//! where X is the number of creatures those opponents control."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("CallTheCoppercoats.CallTheCoppercoatsEffect", apply).tokens(&["HumanSoldierToken"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut total = 0i32;
    if let Some(group) = cx.legal.first() {
        for t in group {
            if let Target::Player(seat) = *t {
                let count = game
                    .battlefield
                    .iter()
                    .filter(|&&o| game.obj(o).controller == seat && game.has_type(o, CardType::Creature))
                    .count() as i32;
                total += count;
            }
        }
    }
    if total > 0 {
        cx.create_tokens(game, d, &cx.tokens[0], total);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
