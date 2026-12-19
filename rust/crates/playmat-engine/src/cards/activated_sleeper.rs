//! Activated Sleeper: "Flash. You may have Activated Sleeper enter the battlefield as a copy of any creature card in
//! a graveyard that was put there from the battlefield this turn, except it's a Phyrexian in addition to its other
//! types."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ActivatedSleeper.ActivatedSleeperEffect", apply)];

/// Optionally enters as a copy of a creature card in any graveyard that was put there from the battlefield this turn
/// (`game.watch.to_graveyard`), adding the Phyrexian subtype.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let possible: Vec<ObjId> = game
        .players
        .iter()
        .flat_map(|p| p.graveyard.iter().copied())
        .filter(|&c| {
            let o = game.obj(c);
            game.has_type(c, CardType::Creature)
                && game.watch.to_graveyard.iter().any(|&(id, z, from_bf)| from_bf && id == c && z == o.zcc)
        })
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &possible, &possible, 1, 1, &rule)?;
    let Some(&copy_from) = chosen.first() else { return Some(()) };
    let mut copy = (*game.obj(copy_from).copiable()).clone();
    if !copy.subtypes.iter().any(|s| s == "Phyrexian") {
        copy.subtypes.push("Phyrexian".into());
    }
    let copy = Arc::new(copy);
    let o = game.obj_mut(src);
    if o.printed_def.is_none() {
        o.printed_def = Some(o.def.clone());
    }
    o.copied_def = Some(copy.clone());
    o.def = copy;
    Some(())
}
