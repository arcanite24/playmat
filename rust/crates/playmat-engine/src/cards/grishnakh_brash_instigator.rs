//! Grishnakh, Brash Instigator: "When Grishnakh enters, amass Orcs 2. When you do, until end of turn, gain control
//! of target nonlegendary creature an opponent controls with power less than or equal to the amassed Army's power.
//! Untap that creature. It gains haste until end of turn."

use super::*;
use crate::card::TargetDef;

const REFLEXIVE: &str = "GrishnakhBrashInstigator.GrishnakhBrashInstigatorReflexiveEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("GrishnakhBrashInstigator.GrishnakhBrashInstigatorEffect", apply)
        .effects(&["new AmassEffect(2, SubType.ORC)"]),
    Handler::effect(REFLEXIVE, reflexive),
];

/// Amasses Orcs 2, then queues the reflexive triggered ability targeting a nonlegendary creature an opponent controls
/// with power less than or equal to the amassed Army's power.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(army) = super::widespread_brutality::amass(game, d, cx, 2)? else {
        return Some(());
    };
    let army_power = game.power_toughness(army).0;
    let filter = Filter::of(vec![
        Pred::Type { t: CardType::Creature },
        Pred::Controller { who: "opponent".into() },
        Pred::Not { x: Box::new(Pred::Supertype { s: "LEGENDARY".into() }) },
        Pred::Power { cmp: Cmp::OrLess, n: army_power },
    ]);
    let effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardEffect",
        "handler": REFLEXIVE
    }))
    .ok()?;
    let delayed = Delayed {
        rule: "until end of turn, gain control of target nonlegendary creature an opponent controls with power less \
               than or equal to the amassed Army's power. Untap that creature. It gains haste until end of turn."
            .into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![effect],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![TargetDef::TargetPermanent {
            filter,
            min: 1,
            max: 1,
            distribute: None,
            x_count: false,
            count: None,
        }],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}

/// Gains control of the targeted creature until end of turn, untaps it, and grants it haste until end of turn.
fn reflexive(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0).filter(|&o| game.obj(o).zone == Zone::Battlefield) else {
        return Some(());
    };
    let before = game.obj(target).controller;
    let zcc = game.obj(target).zcc;
    game.control_changes.push(crate::state::ControlChange {
        target,
        zcc,
        to: you,
        before,
        until: crate::state::ControlUntil::EndOfTurn,
    });
    if before != you {
        set_controller(game, target, you);
    }
    refresh_control(game);
    untap_permanent(game, target);
    Arc::make_mut(&mut game.grants).push(crate::state::Grant {
        target,
        zcc,
        ability: AbilityDef::HasteAbility,
        until_end_of_turn: true,
        until_turn_of: None,
    });
    Some(())
}
