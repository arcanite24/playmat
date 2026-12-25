//! Abdel Adrian, Gorion's Ward: "When Abdel Adrian, Gorion's Ward enters the battlefield, exile any number of other
//! nonland permanents you control until Abdel Adrian leaves the battlefield. Create a 1/1 white Soldier creature token
//! for each permanent exiled this way."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("AbdelAdrianGorionsWard.AbdelAdrianGorionsWardEffect", apply).tokens(&["SoldierToken"])];

/// With Abdel Adrian still on the battlefield, lets you choose any number of other nonland permanents you control,
/// exiles them into its exile zone until it leaves the battlefield, and creates a 1/1 white Soldier token for each
/// permanent exiled this way.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            o != src && !game.obj(o).phased_out && game.obj(o).controller == you && !game.has_type(o, CardType::Land)
        })
        .collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards_rounds_rule(game, d, you, &possible, 0, usize::MAX, &rule)?;
    let mut exiled = 0i32;
    for o in chosen {
        if game.obj(o).zone == Zone::Battlefield {
            game.move_to(o, Zone::Exile);
            if game.obj(o).zone == Zone::Exile {
                game.exiled_until_leaves.push((src, zcc, o));
                exiled += 1;
            }
        }
    }
    if exiled > 0 {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, exiled);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
