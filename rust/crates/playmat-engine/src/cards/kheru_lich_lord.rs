//! Kheru Lich Lord: "At the beginning of your upkeep, you may pay {2}{B}. If you do, return a creature card at random
//! from your graveyard to the battlefield. It gains flying, trample, and haste. Exile that card at the beginning of
//! the next end step. If that card would leave the battlefield, exile it instead of putting it anywhere else."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KheruLichLord.KheruLichLordEffect", apply)];

/// Returns a random creature card from the controller's graveyard to the battlefield, grants flying, trample, and
/// haste until end of turn, schedules exile at the beginning of the next end step, and replaces leaving the
/// battlefield with exile for as long as it remains on the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| game.has_type(c, CardType::Creature))
        .collect();
    if cards.is_empty() {
        return Some(());
    }
    let i = if cards.len() < 2 { 0 } else { game.rng.next_int_bound(cards.len() as i32) as usize };
    let card = cards[i];
    if !put_cards(game, d, you, &[card], crate::card::PutCards::Battlefield) {
        return None;
    }
    if game.obj(card).zone == Zone::Battlefield {
        let zcc = game.obj(card).zcc;
        let grants = Arc::make_mut(&mut game.grants);
        for ability in [AbilityDef::FlyingAbility, AbilityDef::TrampleAbility, AbilityDef::HasteAbility] {
            grants.push(crate::state::Grant {
                target: card,
                zcc,
                ability,
                until_end_of_turn: true,
                until_turn_of: None,
            });
        }
        let delayed = Delayed {
            rule: "At the beginning of the next end step, exile that permanent.".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::ExileTargetEffect],
            source_zcc: cx.source.1,
            fixed: vec![(card, zcc)],
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
        game.obj_mut(card).unearthed = true;
    }
    Some(())
}
