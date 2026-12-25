//! Jon Irenicus, Shattered One: "At the beginning of your end step, target opponent gains control of up to one
//! target creature you control. Put two +1/+1 counters on it and tap it. It's goaded for the rest of the game and it
//! gains 'This creature can't be sacrificed.' Whenever a creature you own but don't control attacks, you draw a card."

use super::*;
use crate::card::{AbilityDef, Duration};
use crate::state::{ControlChange, ControlUntil};

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "JonIrenicusShatteredOne.JonIrenicusShatteredOneEffect",
    apply,
)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (Some(opp), Some(creature)) = (cx.player(0), cx.obj(1)) else {
        return Some(());
    };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let before = game.obj(creature).controller;
    let zcc = game.obj(creature).zcc;
    game.control_changes.push(ControlChange {
        target: creature,
        zcc,
        to: opp,
        before,
        until: ControlUntil::Forever,
    });
    if before != opp {
        set_controller(game, creature, opp);
    }
    refresh_control(game);
    add_counters_by(game, creature, "+1/+1", 2, Some(you));
    tap(game, creature);
    let zcc = game.obj(creature).zcc;
    game.goaded.push((creature, zcc, usize::MAX));
    let cant_sac = AbilityDef::SimpleStaticAbility {
        effects: vec![EffectDef::CantBeSacrificedSourceEffect],
        graveyard: false,
        rule: "This creature can't be sacrificed.".into(),
    };
    let e = EffectDef::GainAbilityTargetEffect {
        ability: Box::new(cant_sac),
        duration: Duration::WhileOnBattlefield,
    };
    cx.run_on(game, d, &[e], vec![Target::Obj(creature)]);
    Some(())
}
