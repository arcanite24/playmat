//! Primal Adversary: "When Primal Adversary enters the battlefield, you may pay {1}{G} any number of times. When you
//! pay this cost one or more times, put that many +1/+1 counters on Primal Adversary, then up to that many target lands
//! you control become 3/3 Wolf creatures with haste that are still lands."

use super::*;
use crate::card::ManaCost;

const REFLEXIVE_RULE: &str = "Put that many +1/+1 counters on {this}, \
    then up to that many target lands you control become 3/3 Wolf creatures with haste that are still lands.";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("PrimalAdversary.DoIfAnyNumberCostPaid", apply).effects(&[
        r#"new BecomesCreatureTargetEffect(new CreatureToken(3, 3, "3/3 Wolf creature with haste that's still a land", SubType.WOLF).withAbility(HasteAbility.getInstance()), false, true, Duration.Custom)"#,
    ]),
];

/// Prompts repeatedly to pay {1}{G}. If paid one or more times, puts a reflexive triggered ability onto `game.pending`
/// that puts that many +1/+1 counters on Primal Adversary and animates up to that many target lands you control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mana = ManaCost::parse("{1}{G}").ok()?;
    let src_name = game.obj(cx.source_id()).name().to_string();
    let mut times = 0;
    loop {
        let message = format!(
            "Pay {{1}}{{G}} to put that many +1/+1 counters on {src_name}, \
             then up to that many target lands you control become 3/3 Wolf creatures with haste that are still lands? \
             You have paid this cost {times} time{}",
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
    if times > 0 {
        let counters: EffectDef = serde_json::from_value(serde_json::json!({
            "class": "AddCountersSourceEffect",
            "counter": {"name": "+1/+1", "amount": times}
        }))
        .ok()?;
        let becomes = cx.effects.first()?.clone();
        let target: TargetDef = serde_json::from_value(serde_json::json!({
            "class": "TargetPermanent",
            "min": 0,
            "max": times,
            "filter": [
                {"p": "type", "t": "LAND"},
                {"p": "controller", "who": "you"}
            ]
        }))
        .ok()?;
        let delayed = Delayed {
            rule: REFLEXIVE_RULE.into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![counters, becomes],
            source_zcc: cx.source.1,
            fixed: Vec::new(),
            return_tapped: Vec::new(),
            targets: vec![target],
            condition: None,
        };
        game.pending.push(StackItem {
            delayed: Some(Arc::new(delayed)),
            x: times,
            ..StackItem::spell(cx.source_id(), you)
        });
    }
    Some(())
}
