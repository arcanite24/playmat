//! Elite Arcanist: "When Elite Arcanist enters, you may exile an instant card from your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EliteArcanist.EliteArcanistImprintEffect", apply)];

/// Exiles a chosen instant card from the controller's hand and imprints it on Elite Arcanist.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let hand = game.player(you).hand.clone();
    let eligible: Vec<ObjId> =
        hand.iter().copied().filter(|&c| game.has_type(c, CardType::Instant)).collect();
    if hand.is_empty() || eligible.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &hand, &eligible, 1, 1, &item_rule(game, cx.item))?.first().copied();
    let Some(card) = chosen else { return Some(()) };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile && cx.source_on_battlefield(game) {
        game.obj_mut(card).exiled_with = Some((src, zcc));
        game.exiled_for_source.push((src, zcc, card));
        let name = game.obj(card).name().to_string();
        game.obj_mut(src).add_info("imprint", &format!("[Exiled card - {name}]"));
    }
    Some(())
}
