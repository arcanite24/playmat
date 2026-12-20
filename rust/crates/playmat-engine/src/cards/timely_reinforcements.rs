//! Timely Reinforcements: "If you have less life than an opponent, you gain 6 life. If you control fewer creatures
//! than an opponent, create three 1/1 white Soldier creature tokens."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("TimelyReinforcements.TimelyReinforcementsEffect", apply).tokens(&["SoldierToken"])];

/// Checks whether the controller has less life or controls fewer creatures than any living opponent, gaining 6 life
/// and/or creating three 1/1 white Soldier tokens accordingly.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let count_creatures = |seat: Seat| {
        game.battlefield
            .iter()
            .filter(|&&p| {
                let o = game.obj(p);
                !o.phased_out && o.controller == seat && game.has_type(p, CardType::Creature)
            })
            .count()
    };
    let my_life = game.player(you).life;
    let my_creatures = count_creatures(you);
    let mut less_life = false;
    let mut less_creatures = false;
    for opp in game.opponents_of(you) {
        if game.player(opp).lost {
            continue;
        }
        if game.player(opp).life > my_life {
            less_life = true;
        }
        if count_creatures(opp) > my_creatures {
            less_creatures = true;
        }
        if less_life && less_creatures {
            break;
        }
    }
    if less_life {
        gain_life(game, you, 6);
    }
    if less_creatures {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, 3);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
