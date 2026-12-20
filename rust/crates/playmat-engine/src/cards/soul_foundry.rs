//! Soul Foundry: "Imprint - When Soul Foundry enters, you may exile a creature card from your hand. {X}, {T}: Create
//! a token that's a copy of the exiled card. X is the mana value of that card."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SoulFoundry.SoulFoundryImprintEffect", imprint),
    Handler::effect("SoulFoundry.SoulFoundryEffect", create_copy),
];

/// Exiles a chosen creature card from the controller's hand and imprints it on Soul Foundry.
fn imprint(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let creatures: Vec<ObjId> = hand.iter().copied().filter(|&c| game.has_type(c, CardType::Creature)).collect();
    if creatures.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &hand, &creatures, 1, 1, &item_rule(game, cx.item))?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    let src = cx.source_id();
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile && cx.source_on_battlefield(game) {
        let zcc = game.obj(src).zcc;
        game.obj_mut(card).exiled_with = Some((src, zcc));
        game.exiled_for_source.push((src, zcc, card));
        let name = game.obj(card).name().to_string();
        game.obj_mut(src).add_info("imprint", &format!("[Imprinted card - {name}]"));
    }
    Some(())
}

/// Creates a token that is a copy of the first imprinted card still in exile.
fn create_copy(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    let imprinted = game
        .exiled_for_source
        .iter()
        .find_map(|&(s, z, c)| {
            if s == src && z == zcc && game.obj(c).zone == Zone::Exile {
                Some(c)
            } else {
                None
            }
        });
    if let Some(card) = imprinted {
        token_copy_with(game, d, card, cx.controller(), None, false);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
