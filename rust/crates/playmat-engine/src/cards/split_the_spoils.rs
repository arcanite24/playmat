//! Split the Spoils: "Exile up to five target permanent cards from your graveyard and separate them into two piles. An
//! opponent chooses one of those piles. Put that pile into your hand and the other into your graveyard."

use super::*;
use crate::card::TargetDef;

pub const HANDLERS: &[Handler] = &[Handler::effect("SplitTheSpoils.SplitTheSpoilsEffect", apply)];

/// Exiles the target graveyard cards, has the controller split them into two piles, has a chosen opponent pick one
/// pile to go to the controller's hand, and puts the other pile into the graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let targets: Vec<ObjId> = cx.objs(0).into_iter().filter(|c| game.obj(*c).zone == Zone::Graveyard).collect();
    if targets.is_empty() {
        return Some(());
    }
    let mut exiled = Vec::new();
    for c in targets {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            exiled.push(c);
        }
    }
    if exiled.is_empty() {
        return Some(());
    }
    let max_pile1 = exiled.len().min(5);
    let pile1 = choose_cards(game, d, you, &exiled, &exiled, 0, max_pile1, "To put in pile 1")?;
    let pile2: Vec<ObjId> = exiled.into_iter().filter(|c| !pile1.contains(c)).collect();
    let src = cx.source_id();
    let prev = game.choosing_player;
    game.choosing_player = true;
    let chosen_opp = if target_possible(game, you, &TargetDef::TargetOpponent, Some(src)) {
        choose_target(game, d, you, &TargetDef::TargetOpponent, Some(src), "", false)
    } else {
        Some(Vec::new())
    };
    game.choosing_player = prev;
    let Some(Target::Player(opponent)) = chosen_opp?.first().copied() else {
        return Some(());
    };
    let take_pile1 = choose_use(game, d, opponent, "Choose a pile to go to hand (the other goes to graveyard)")?;
    let (to_hand, to_grave) = if take_pile1 { (pile1, pile2) } else { (pile2, pile1) };
    for c in to_hand {
        game.move_to(c, Zone::Hand);
    }
    for c in to_grave {
        game.move_to(c, Zone::Graveyard);
    }
    Some(())
}
