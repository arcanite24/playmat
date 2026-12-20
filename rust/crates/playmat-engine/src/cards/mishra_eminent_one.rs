//! Mishra, Eminent One: "At the beginning of combat on your turn, create a token that's a copy of target noncreature
//! artifact you control, except its name is Mishra's Warform and it's a 4/4 Construct artifact creature in addition to
//! its other types. It gains haste until end of turn. Sacrifice it at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MishraEminentOne.MishraEminentOneEffect", apply)];

/// Creates a token copy named Mishra's Warform (4/4 Construct artifact creature in addition to its other types),
/// grants it haste until end of turn, and sacrifices it at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(of) = cx.obj(0) else {
        return Some(());
    };
    let made = token_copy_modified(game, d, of, you, 1, &|def: &mut CardDef| {
        def.name = "Mishra's Warform".into();
        def.remove_pt_cda();
        def.power = 4;
        def.toughness = 4;
        if !def.types.contains(&CardType::Artifact) {
            def.types.push(CardType::Artifact);
        }
        if !def.types.contains(&CardType::Creature) {
            def.types.push(CardType::Creature);
        }
        if !def.subtypes.iter().any(|s| s == "Construct") {
            def.subtypes.push("Construct".into());
        }
    });
    if d.stopped() {
        return None;
    }
    let alive: Vec<ObjId> = made.into_iter().filter(|&t| game.obj(t).zone == Zone::Battlefield).collect();
    for &t in &alive {
        let zcc = game.obj(t).zcc;
        Arc::make_mut(&mut game.grants).push(crate::state::Grant {
            target: t,
            zcc,
            ability: AbilityDef::HasteAbility,
            until_end_of_turn: true,
            until_turn_of: None,
        });
    }
    remove_tokens_at_next_end_step(game, &alive, cx.source_id(), you, false);
    Some(())
}
