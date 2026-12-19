//! Invasion of Amonkhet // Lazotep Convert: "You may have Lazotep Convert enter as a copy of any creature card in a
//! graveyard, except it's a 4/4 black Zombie in addition to its other colors and types."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("InvasionOfAmonkhet.LazotepConvertCopyEffect", copy_from_graveyard)];

/// Optionally enters as a copy of a creature card in any graveyard (not targeting, `TargetCardInGraveyard(0, 1)`),
/// except it is a 4/4 black Zombie in addition to its other colors and types.
fn copy_from_graveyard(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let possible: Vec<ObjId> = game
        .players
        .iter()
        .flat_map(|p| p.graveyard.iter().copied())
        .filter(|&c| game.has_type(c, CardType::Creature))
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let msg = format!("Use effect of {}?", game.obj(src).def.name);
    if !choose_use(game, d, you, &msg)? {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &possible, &possible, 0, 1, "creature card in a graveyard")?;
    let Some(&copy_from) = chosen.first() else { return Some(()) };
    let mut copy = (*game.obj(copy_from).copiable()).clone();
    copy.remove_pt_cda();
    copy.power = 4;
    copy.toughness = 4;
    let can_gain_subtype = crate::card::NON_CREATURE_TYPES.contains(&"Zombie")
        || copy.types.contains(&CardType::Creature)
        || copy.types.contains(&CardType::Kindred);
    if can_gain_subtype && !copy.subtypes.iter().any(|s| s == "Zombie") {
        copy.subtypes.push("Zombie".into());
    }
    if !copy.colors.contains(&Color::B) {
        copy.colors.push(Color::B);
    }
    copy.colors = Color::ALL.iter().copied().filter(|c| copy.colors.contains(c)).collect();
    let copy = Arc::new(copy);
    let o = game.obj_mut(src);
    if o.printed_def.is_none() {
        o.printed_def = Some(o.def.clone());
    }
    o.copied_def = Some(copy.clone());
    o.def = copy;
    Some(())
}
