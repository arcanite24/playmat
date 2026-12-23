//! Semblance Anvil: "Imprint - When Semblance Anvil enters, you may exile a nonland card from your hand. Spells you
//! cast that share a card type with the exiled card cost {2} less to cast."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SemblanceAnvil.SemblanceAnvilEffect", apply),
    Handler::cost(
        "SemblanceAnvil.SemblanceAnvilCostReductionEffect",
        CostKind::Reduce,
        shares_type_with_imprinted,
        reduce_two,
    ),
];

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

/// True for a spell cast by Semblance Anvil's controller that shares a card type with the imprinted card.
fn shares_type_with_imprinted(game: &Game, cx: &StaticCx, cc: &CostCx) -> bool {
    if cc.ability.is_some() || cc.seat != cx.controller {
        return false;
    }
    let src_zcc = game.obj(cx.source).zcc;
    let Some((_, _, imprinted)) = game
        .exiled_for_source
        .iter()
        .find(|&&(s, z, c)| s == cx.source && z == src_zcc && game.obj(c).zone == Zone::Exile)
    else {
        return false;
    };
    let imp_types = &game.obj(*imprinted).def.types;
    cc.face.types.iter().any(|t| imp_types.contains(t))
}

fn reduce_two(_game: &Game, _cx: &StaticCx, _cc: &CostCx, cost: &mut ManaCost) {
    cost.generic = cost.generic.saturating_sub(2);
}
