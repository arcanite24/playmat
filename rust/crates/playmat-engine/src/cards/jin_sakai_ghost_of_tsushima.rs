//! Jin Sakai, Ghost of Tsushima: "Whenever a creature you control attacks a player, if no other creatures are
//! attacking that player, choose one: Standoff (It gains double strike until end of turn) or Ghost (It can't be
//! blocked this turn)."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "JinSakaiGhostOfTsushima.JinSakaiGhostOfTsushimaTriggeredAbility",
        "new AttacksAllTriggeredAbility(new JinSakaiGhostOfTsushimaEffect(), false, StaticFilters.FILTER_CONTROLLED_CREATURE, SetTargetPointer.PERMANENT, false)",
        only_attacker_at_player,
    ),
    Handler::effect("JinSakaiGhostOfTsushima.JinSakaiGhostOfTsushimaEffect", apply),
];

fn only_attacker_at_player(game: &Game, item: &StackItem) -> bool {
    let Some(Target::Obj(attacker)) = item.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    let o = game.obj(attacker);
    if o.controller != item.controller {
        return false;
    }
    let Some(defender) = o.attacking else {
        return false;
    };
    if o.attacking_pw.is_some() {
        return false;
    }
    let count = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let co = game.obj(id);
            co.attacking == Some(defender) && co.attacking_pw.is_none()
        })
        .count();
    count == 1
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(attacker) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(attacker).zone != Zone::Battlefield {
        return Some(());
    }
    let q = Query::Choice {
        message: "Choose one: Standoff (double strike) or Ghost (can't be blocked this turn)".into(),
        choices: vec![
            "Standoff - It gains double strike until end of turn.".into(),
            "Ghost - It can't be blocked this turn.".into(),
        ],
    };
    let ghost = loop {
        match ask(game, d, cx.controller(), &q) {
            Answer::Text(s) if s.starts_with("Ghost") => break true,
            Answer::Text(s) if s.starts_with("Standoff") => break false,
            Answer::Stop => return None,
            _ => {}
        }
    };
    let e = if ghost {
        EffectDef::CantBeBlockedTargetEffect {
            duration: crate::card::Duration::EndOfTurn,
        }
    } else {
        EffectDef::GainAbilityTargetEffect {
            ability: Box::new(AbilityDef::DoubleStrikeAbility),
            duration: crate::card::Duration::EndOfTurn,
        }
    };
    cx.run(game, d, &[e]);
    Some(())
}
