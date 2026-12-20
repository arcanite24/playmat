//! Echoing Deeps: "You may have Echoing Deeps enter tapped as a copy of any land card in a graveyard, except it's a
//! Cave in addition to its other types. {T}: Add {C}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EchoingDeeps.EchoingDeepsEffect", apply)];

/// Optionally enters tapped as a copy of any land card in any graveyard, adding the Cave subtype.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let possible: Vec<ObjId> = game
        .players
        .iter()
        .flat_map(|p| p.graveyard.iter().copied())
        .filter(|&c| game.has_type(c, CardType::Land))
        .collect();
    let rule = item_rule(game, cx.item);
    let Some(&copy_from) = choose_cards(game, d, you, &possible, &possible, 0, 1, &rule)?.first() else {
        return Some(());
    };
    game.obj_mut(src).tapped = true;
    let mut copy = (*game.obj(copy_from).copiable()).clone();
    if !copy.subtypes.iter().any(|s| s == "Cave") {
        copy.subtypes.push("Cave".into());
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
