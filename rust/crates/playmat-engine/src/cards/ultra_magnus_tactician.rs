//! Ultra Magnus, Tactician: "Whenever Ultra Magnus attacks, you may put an artifact creature card from your hand
//! onto the battlefield tapped and attacking. If you do, convert Ultra Magnus at end of combat."

use super::*;
use crate::card::PutCards;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("UltraMagnusTactician.UltraMagnusTacticianEffect", apply),
    Handler::condition("UltraMagnusTactician.UltraMagnusArmoredCarrierCondition", formidable_attacking),
];

fn formidable_attacking(game: &Game, you: Seat, _source: ObjId) -> bool {
    let total: i32 = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            let obj = game.obj(o);
            obj.controller == you && obj.attacking.is_some() && game.has_type(o, CardType::Creature)
        })
        .map(|o| game.power_toughness(o).0)
        .sum();
    total >= 8
}

/// Lets the controller put an artifact creature card from hand onto the battlefield tapped and attacking, and
/// schedules converting the source at end of combat.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let possible: Vec<ObjId> = hand
        .iter()
        .copied()
        .filter(|&c| game.has_type(c, CardType::Artifact) && game.has_type(c, CardType::Creature))
        .collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &hand, &possible, 0, 1, &rule)?;
    let Some(card) = chosen.first().copied() else {
        return Some(());
    };
    if !put_cards(game, d, you, &[card], PutCards::BattlefieldTapped) {
        return None;
    }
    if game.obj(card).zone != Zone::Battlefield {
        return Some(());
    }
    let defender = game.opponent(you);
    let pw = choose_defender(game, d, you, defender)?;
    let o = game.obj_mut(card);
    o.attacking = Some(defender);
    o.attacking_pw = pw;
    join_combat(game, card);
    let delayed = Delayed {
        rule: "At end of combat, convert {this}.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::TransformSourceEffect],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_end_of_combat
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}
