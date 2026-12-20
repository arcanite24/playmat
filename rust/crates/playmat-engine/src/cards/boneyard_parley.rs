//! Boneyard Parley: "Exile up to five target creature cards from graveyards. An opponent separates those cards into
//! two piles. Put all cards from the pile of your choice onto the battlefield under your control and the rest into
//! their owners' graveyards."

use super::*;
use crate::card::PutCards as P;

pub const HANDLERS: &[Handler] = &[Handler::effect("BoneyardParley.BoneyardParleyEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let targets = cx.objs(0);
    if targets.is_empty() {
        return Some(());
    }
    for c in &targets {
        game.move_to(*c, Zone::Exile);
    }
    let exiled: Vec<ObjId> = targets
        .into_iter()
        .filter(|c| game.obj(*c).zone == Zone::Exile && !game.obj(*c).token)
        .collect();
    if exiled.is_empty() {
        return Some(());
    }
    if !game.opponents_of(you).iter().any(|p| !game.player(*p).lost) {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_target(game, d, you, &TargetDef::TargetOpponent, Some(cx.source_id()), &rule, false)?;
    let opponent = match chosen.first().copied() {
        Some(Target::Player(p)) => p,
        _ => return Some(()),
    };
    let pile1 = choose_cards(game, d, opponent, &exiled, &exiled, 0, exiled.len(), "cards to put in the first pile")?;
    let pile2: Vec<ObjId> = exiled.into_iter().filter(|c| !pile1.contains(c)).collect();
    let first_to_battlefield = choose_use(game, d, you, "Choose a pile to put onto the battlefield.")?;
    let (z1, z2) = if first_to_battlefield {
        (P::Battlefield, P::Graveyard)
    } else {
        (P::Graveyard, P::Battlefield)
    };
    if !put_cards(game, d, you, &pile1, z1) || !put_cards(game, d, you, &pile2, z2) {
        return None;
    }
    Some(())
}
