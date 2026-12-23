//! Lodestone Bauble: "{1}, {T}, Sacrifice Lodestone Bauble: Put up to four target basic land cards from a player's
//! graveyard on top of their library in any order. That player draws a card at the beginning of the next turn's
//! upkeep."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("LodestoneBauble.LodestoneBaubleEffect", apply),
    Handler::effect("LodestoneBauble.LodestoneBaubleDrawEffect", draw_later),
    Handler::target(
        "LodestoneBauble.LodestoneBaubleTarget",
        "new TargetCardInGraveyard(0, 4, StaticFilters.FILTER_CARD_BASIC_LANDS)",
        in_target_players_graveyard,
    ),
];

fn in_target_players_graveyard(game: &Game, _you: Seat, _src: Option<ObjId>, id: ObjId) -> bool {
    let Some(Target::Player(p)) = game.chosen_before.first() else {
        return true;
    };
    game.obj(id).owner == *p
}

fn draw_later(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let delayed = Delayed {
        rule: "That player draws a card at the beginning of the next turn's upkeep.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::DrawCardTargetEffect { amount: Amount::Fixed(1), optional: false }],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    let mut item = StackItem::spell(cx.source_id(), cx.controller());
    item.delayed = Some(Arc::new(delayed));
    item.targets = vec![vec![Target::Player(target_player)]];
    item.target_zcc = vec![vec![0]];
    game.at_next_upkeep.push(item);
    Some(())
}

/// Puts up to four targeted basic land cards from the graveyard on top of their owner's library in any order chosen by
/// the controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let cards: Vec<ObjId> = cx.objs(1).into_iter().filter(|c| game.obj(*c).zone == Zone::Graveyard).collect();
    if !cards.is_empty() && !put_on_library(game, d, cx.controller(), &cards, true, true) {
        return None;
    }
    Some(())
}
