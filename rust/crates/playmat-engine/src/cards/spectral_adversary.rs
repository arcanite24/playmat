//! Spectral Adversary: "Flash. Flying. When Spectral Adversary enters the battlefield, you may pay {1}{U} any
//! number of times. When you pay this cost one or more times, put that many +1/+1 counters on Spectral Adversary,
//! then up to that many other target artifacts, creatures, and/or enchantments phase out."

use super::*;
use crate::card::CounterDef;

const REFLEXIVE_RULE: &str = "Put that many +1/+1 counters on {this}, then up to that many other target artifacts, creatures, and/or enchantments phase out.";

pub const HANDLERS: &[Handler] = &[Handler::effect("SpectralAdversary.DoIfAnyNumberCostPaid", apply)];

/// Repeats asking whether to pay {1}{U} until the player declines or fails to pay. If paid one or more times,
/// fires the reflexive triggered ability that puts that many +1/+1 counters on Spectral Adversary and phases out
/// up to that many other target artifacts, creatures, and/or enchantments.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let mana = ManaCost::parse("{1}{U}").ok()?;
    let cost_phrase = costs_prompt(&[CostDef::ManaCost { cost: "{1}{U}".into() }]);
    let reason = strip_html_rule(REFLEXIVE_RULE, game.obj(src).name());
    let mut times: i32 = 0;
    loop {
        let message = format!(
            "{cost_phrase} to {}? You have paid this cost {times} time{}",
            lowercase_first(&reason),
            if times != 1 { "s" } else { "" }
        );
        let yes = loop {
            match ask(game, d, you, &Query::YesNo { message: message.clone() }) {
                Answer::Bool(b) => break b,
                Answer::Stop => return None,
                _ => {}
            }
        };
        if !yes || !pay_mana(game, d, you, &mana) {
            break;
        }
        times += 1;
    }
    if d.stopped() {
        return None;
    }
    if times == 0 {
        return Some(());
    }
    let filter = Filter(vec![
        Pred::Or {
            xs: vec![
                Pred::Type { t: CardType::Artifact },
                Pred::Type { t: CardType::Creature },
                Pred::Type { t: CardType::Enchantment },
            ],
        },
        Pred::Another,
    ]);
    let target = TargetDef::TargetPermanent {
        filter,
        min: 0,
        max: times as usize,
        distribute: None,
        x_count: false,
        count: None,
    };
    let delayed = Delayed {
        rule: REFLEXIVE_RULE.into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![
            EffectDef::AddCountersSourceEffect {
                counter: CounterDef { name: "+1/+1".into(), amount: times },
                amount: None,
            },
            EffectDef::PhaseOutTargetEffect,
        ],
        source_zcc: zcc,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![target],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), x: times, ..StackItem::spell(src, you) });
    Some(())
}
