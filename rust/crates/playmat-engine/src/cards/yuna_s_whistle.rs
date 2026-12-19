//! Yuna's Whistle:
//! "Reveal cards from the top of your library until you reveal a creature card. Put that card into your hand and the
//! rest on the bottom of your library in a random order. When you reveal a creature card this way, put X +1/+1
//! counters on target creature you control, where X is the mana value of that card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("YunasWhistle.YunasWhistleEffect", apply)];

/// Reveals from top of library until a creature card is revealed; moves it to hand, fires the reflexive trigger to
/// put mana-value +1/+1 counters on a target controlled creature, and puts the rest on the bottom randomly.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let library = game.player(controller).library.clone();
    let mut revealed: Vec<ObjId> = Vec::new();
    let mut found: Option<ObjId> = None;
    for c in library {
        revealed.push(c);
        if game.has_type(c, CardType::Creature) {
            found = Some(c);
            break;
        }
    }
    if !revealed.is_empty() {
        let shown: Vec<(ObjId, Zone)> = revealed.iter().map(|c| (*c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc: cx.source.1,
            paren: false,
            cards: shown,
        });
    }
    let Some(card) = found else {
        if !put_on_library(game, d, controller, &revealed, false, false) {
            return None;
        }
        return Some(());
    };
    game.move_to(card, Zone::Hand);
    let mv = game.obj(card).def.mana_value() as i32;
    let word = match mv {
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
    let rule = if mv == 1 {
        format!("put {word} +1/+1 counter on target creature you control.")
    } else {
        format!("put {word} +1/+1 counters on target creature you control.")
    };
    let delayed = Delayed {
        rule,
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::AddCountersTargetEffect {
            counter: crate::card::CounterDef { name: "+1/+1".into(), amount: mv },
            value: None,
            second: false,
        }],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![TargetDef::TargetPermanent {
            filter: crate::card::Filter(vec![
                crate::card::Pred::Type { t: CardType::Creature },
                crate::card::Pred::Controller { who: "you".into() },
            ]),
            min: 1,
            max: 1,
            distribute: None,
            x_count: false,
            count: None,
        }],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), controller) });
    let rest: Vec<ObjId> = revealed.into_iter().filter(|c| game.obj(*c).zone == Zone::Library).collect();
    if !put_on_library(game, d, controller, &rest, false, false) {
        return None;
    }
    Some(())
}
