//! Venerated Teacher: "When Venerated Teacher enters, put two level counters on each creature you control with
//! level up."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("VeneratedTeacher.VeneratedTeacherEffect", apply)];

fn has_level_up(game: &Game, id: ObjId) -> bool {
    game.obj(id).def.abilities.iter().any(|a| {
        matches!(a, AbilityDef::ActivateAsSorceryActivatedAbility { rule, .. } if rule.starts_with("Level up "))
    })
}

/// Puts two level counters on each creature the controller controls that has level up.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let targets: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == you && game.has_type(id, CardType::Creature) && has_level_up(game, id))
        .collect();
    for id in targets {
        let n = counters_to_add(game, id, "level", 2, Some(you), false);
        if n > 0 {
            game.obj_mut(id).add_counters("level", n);
            note(game, EventKind::Counters, Some(you), None, Some(Target::Obj(id)), n);
            counters_put_triggers(game, id, "level", n, Some(you));
        }
    }
    Some(())
}
