//! Spellbinder: "Imprint - When Spellbinder enters, you may exile an instant card from your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Spellbinder.SpellbinderImprintEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    let instants: Vec<ObjId> = hand.iter().copied().filter(|c| game.has_type(*c, CardType::Instant)).collect();
    if hand.is_empty() || instants.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &hand, &instants, 1, 1, &rule)?;
    if let Some(&c) = chosen.first() {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.obj_mut(c).exiled_with = Some(cx.source);
        }
        if cx.source_on_battlefield(game) {
            let text = format!("[Imprinted card - {}]", log::object(game, c));
            game.obj_mut(cx.source_id()).info.push(("imprint".into(), text));
        }
    }
    Some(())
}
