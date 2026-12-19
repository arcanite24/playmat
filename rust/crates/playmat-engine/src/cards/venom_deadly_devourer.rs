//! Venom, Deadly Devourer: "{3}: Exile target creature card from a graveyard. When you do, put X +1/+1 counters on
//! target Symbiote, where X is the exiled card's toughness."

use super::*;
use crate::card::CounterDef;

pub const HANDLERS: &[Handler] = &[Handler::effect("VenomDeadlyDevourer.VenomDeadlyDevourerEffect", apply)];

/// Exiles the target creature card from a graveyard and queues a reflexive trigger to put X +1/+1 counters on target
/// Symbiote, where X is that card's toughness.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let toughness = game.power_toughness(card).1;
    game.move_to(card, Zone::Exile);
    let (src, zcc) = cx.source;
    let symbiote_filter = Filter(vec![Pred::Subtype { s: "Symbiote".into() }]);
    let word = match toughness {
        1 => "a".to_string(),
        2 => "two".to_string(),
        3 => "three".to_string(),
        4 => "four".to_string(),
        5 => "five".to_string(),
        6 => "six".to_string(),
        7 => "seven".to_string(),
        8 => "eight".to_string(),
        9 => "nine".to_string(),
        10 => "ten".to_string(),
        n => n.to_string(),
    };
    let rule = if toughness == 1 {
        format!("put {word} +1/+1 counter on target Symbiote.")
    } else {
        format!("put {word} +1/+1 counters on target Symbiote.")
    };
    let delayed = Delayed {
        rule,
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::AddCountersTargetEffect {
            counter: CounterDef { name: "+1/+1".into(), amount: toughness },
            value: None,
            second: false,
        }],
        source_zcc: zcc,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![TargetDef::TargetPermanent {
            filter: symbiote_filter,
            min: 1,
            max: 1,
            distribute: None,
            x_count: false,
            count: None,
        }],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, cx.controller()) });
    Some(())
}
