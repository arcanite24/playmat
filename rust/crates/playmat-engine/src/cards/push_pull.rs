//! Push // Pull: Push destroys target tapped creature. Pull puts up to two target creature cards from a single
//! graveyard onto the battlefield under your control, gives them haste until end of turn, and sacrifices them at the
//! beginning of the next end step.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PushPull.PullEffect", apply)];

/// Moves up to two target creature cards from a single graveyard to the battlefield under your control, grants them
/// haste until end of turn, and sets a delayed trigger to sacrifice them at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = cx.objs(0).into_iter().filter(|c| game.obj(*c).zone == Zone::Graveyard).collect();
    if cards.is_empty() {
        return Some(());
    }
    if !put_cards(game, d, you, &cards, crate::card::PutCards::Battlefield) {
        return None;
    }
    let entered: Vec<(ObjId, u32)> = cards
        .into_iter()
        .filter(|c| game.obj(*c).zone == Zone::Battlefield)
        .map(|c| (c, game.obj(c).zcc))
        .collect();
    if entered.is_empty() {
        return Some(());
    }
    for (p, _) in &entered {
        grant(game, *p, &AbilityDef::HasteAbility);
    }
    let delayed = Delayed {
        rule: "At the beginning of the next end step, sacrifice them.".into(),
        sacrifice: entered,
        warp_exile: Vec::new(),
        effects: Vec::new(),
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}
