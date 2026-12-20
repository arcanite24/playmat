//! The First Tyrannic War:
//! - I: "You may put a creature card from your hand onto the battlefield. If its mana cost contains {X}, it enters
//!   with a number of +1/+1 counters on it equal to the number of lands you control."
//! - II, III: "Double the number of each kind of counter on target creature you control."

use super::*;
use crate::card::PutCards;
use crate::state::ResolvedStatic;

const ENTER_COUNTERS: &str = "TheFirstTyrannicWar.TheFirstTyrannicWarReplacementEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TheFirstTyrannicWar.TheFirstTyrannicWarFirstEffect", chapter_one),
    Handler::effect("TheFirstTyrannicWar.TheFirstTyrannicWarSecondEffect", chapter_two_three),
    Handler::replacement(ENTER_COUNTERS, &[EventType::EntersBattlefield], enters_applies, enters_replace),
];

/// Lets the controller put up to one creature card from hand onto the battlefield; if its mana cost has {X}, sets up
/// a one-shot replacement so it enters with +1/+1 counters equal to the lands the controller controls.
fn chapter_one(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let creatures: Vec<ObjId> = hand.iter().copied().filter(|&c| game.has_type(c, CardType::Creature)).collect();
    let picked = choose_cards(game, d, you, &hand, &creatures, 0, 1, "creature card from your hand")?;
    let Some(&card) = picked.first() else { return Some(()) };
    if game.obj(card).zone != Zone::Hand {
        return Some(());
    }
    if game.obj(card).def.cost.x > 0 {
        let card_zcc = game.obj(card).zcc;
        let handler: StaticHandler = serde_json::from_value(serde_json::json!(ENTER_COUNTERS)).ok()?;
        let effect = EffectDef::CardStatic {
            handler,
            args: Vec::new(),
            effects: Vec::new(),
            filters: Vec::new(),
            abilities: Vec::new(),
        };
        let ts = game.timestamp();
        game.card_statics.push(ResolvedStatic {
            effect,
            source: cx.source_id(),
            controller: you,
            timestamp: ts,
            targets: vec![(Target::Obj(card), card_zcc)],
            until_turn_of: None,
            lasting: false,
        });
    }
    if !put_cards(game, d, you, &[card], PutCards::Battlefield) {
        return None;
    }
    Some(())
}

fn enters_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else { return false };
    cx.left(game, 1) > 0 && matches!(cx.targets.first(), Some((Target::Obj(o), _)) if *o == id)
}

fn enters_replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if let Some(id) = ev.target {
        let lands = game
            .battlefield
            .iter()
            .filter(|&&p| {
                !game.obj(p).phased_out && game.obj(p).controller == cx.controller && game.has_type(p, CardType::Land)
            })
            .count() as i32;
        if lands > 0 {
            add_counters_by(game, id, "+1/+1", lands, Some(cx.controller));
        }
        cx.set_left(game, 0);
    }
    false
}

/// Doubles the number of each kind of counter on the targeted creature.
fn chapter_two_three(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let counters = game.obj(target).counters.clone();
    for (name, count) in counters {
        if count > 0 {
            put_counters(game, target, &name, count, you);
        }
    }
    Some(())
}
