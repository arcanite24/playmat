//! Semblance Anvil: "Imprint - When Semblance Anvil enters, you may exile a nonland card from your hand. Spells you
//! cast that share a card type with the exiled card cost {2} less to cast."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SemblanceAnvil.SemblanceAnvilEffect", apply)];

/// Exiles a chosen nonland card from the controller's hand and imprints it on Semblance Anvil.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let nonlands: Vec<ObjId> = hand.iter().copied().filter(|&c| !game.has_type(c, CardType::Land)).collect();
    let chosen = choose_cards(game, d, you, &hand, &nonlands, 1, 1, &item_rule(game, cx.item))?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    let (src, zcc) = cx.source;
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile && cx.source_on_battlefield(game) {
        game.obj_mut(card).exiled_with = Some((src, zcc));
        game.exiled_for_source.push((src, zcc, card));
        let name = game.obj(card).name().to_string();
        game.obj_mut(src).add_info("imprint", &format!("[Imprinted card - {name}]"));
    }
    Some(())
}
