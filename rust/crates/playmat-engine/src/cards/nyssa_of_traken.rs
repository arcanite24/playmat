//! Nyssa of Traken: "Sonic Booster - Whenever Nyssa of Traken attacks, sacrifice any number of artifacts. When you
//! sacrifice one or more artifacts this way, tap up to that many target creatures and draw that many cards."

use super::*;
use crate::card::Pred;

pub const HANDLERS: &[Handler] = &[Handler::effect("NyssaOfTraken.NyssaOfTrakenEffect", apply)];

/// Lets the controller choose any number of artifacts to sacrifice; if one or more are sacrificed, queues the reflexive
/// trigger targeting up to that many creatures to tap and drawing that many cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let artifacts: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == you && game.has_type(id, CardType::Artifact))
        .collect();
    let chosen = if artifacts.is_empty() {
        let _ = ask(game, d, you, &Query::Cards { objs: Vec::new(), required: false });
        if d.stopped() {
            return None;
        }
        Vec::new()
    } else {
        choose_cards_rounds_rule(game, d, you, &artifacts, 0, artifacts.len(), &item_rule(game, cx.item))?
    };
    let mut count = 0usize;
    for id in chosen {
        if game.obj(id).zone == Zone::Battlefield {
            sacrifice(game, id);
            if game.obj(id).zone != Zone::Battlefield {
                count += 1;
            }
        }
    }
    if count < 1 {
        return Some(());
    }
    let target = TargetDef::TargetPermanent {
        filter: Filter(vec![Pred::Type { t: CardType::Creature }]),
        min: 0,
        max: count,
        distribute: None,
        x_count: false,
        count: None,
    };
    let effects = vec![
        EffectDef::TapTargetEffect,
        EffectDef::DrawCardSourceControllerEffect { amount: Amount::Fixed(count as i32) },
    ];
    let word = if count == 1 { "one".to_string() } else { log::number(count) };
    let draw_word = if count == 1 { "a".to_string() } else { log::number(count) };
    let creature_word = if count == 1 { "creature" } else { "creatures" };
    let card_word = if count == 1 { "card" } else { "cards" };
    let delayed = Delayed {
        rule: format!("tap up to {word} target {creature_word} and draw {draw_word} {card_word}."),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects,
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![target],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}
