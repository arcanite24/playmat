//! Keen Duelist: "At the beginning of your upkeep, you and target opponent each reveal the top card of your library.
//! You each lose life equal to the mana value of the card revealed by the other player. You each put the card you
//! revealed into your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KeenDuelist.KeenDuelistEffect", apply)];

/// Reveals the top card of the controller's and target opponent's libraries, causes each player to lose life equal to
/// the other player's revealed card's mana value, then puts each revealed card into its owner's hand.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    let my_card = game.player(you).library.first().copied();
    let their_card = game.player(opp).library.first().copied();
    let mut revealed = Vec::new();
    if let Some(c) = my_card {
        revealed.push((c, Zone::Library));
    }
    if let Some(c) = their_card {
        revealed.push((c, Zone::Library));
    }
    if !revealed.is_empty() {
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc: cx.source.1,
            paren: false,
            cards: revealed,
        });
    }
    let src = cx.source_id();
    if let Some(c) = their_card {
        let mv = game.obj(c).def.mana_value() as i32;
        if mv > 0 {
            lose_life_by(game, you, mv, Some(src), false);
        }
    }
    if let Some(c) = my_card {
        let mv = game.obj(c).def.mana_value() as i32;
        if mv > 0 {
            lose_life_by(game, opp, mv, Some(src), false);
        }
    }
    if let Some(c) = my_card {
        game.move_to(c, Zone::Hand);
    }
    if let Some(c) = their_card {
        game.move_to(c, Zone::Hand);
    }
    Some(())
}
