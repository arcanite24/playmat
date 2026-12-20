//! Xu-Ifit, Osteoharmonist: "{T}: Return target creature card from your graveyard to the battlefield. It's a Skeleton
//! in addition to its other types and has no abilities. Activate only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("XuIfitOsteoharmonist.XuIfitOsteoharmonistEffect", apply)];

/// Layer 4 adds Skeleton (in addition to other types) and layer 6 removes all abilities for as long as the returned
/// creature remains on the battlefield (`Duration.Custom`).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(o) = cx.obj(0).filter(|o| game.obj(*o).zone == Zone::Battlefield) else {
        return Some(());
    };
    let at = game.timestamp();
    let ob = game.obj_mut(o);
    ob.lost_all_at = at;
    if let Some(def) = ob.becomes_base.take() {
        ob.def = def;
    }
    let old = ob.def.clone();
    if ob.printed_def.is_none() {
        ob.printed_def = Some(ob.until_end_of_turn_def.clone().unwrap_or_else(|| old.clone()));
    }
    let mut def = (*old).clone();
    let can_gain = crate::card::NON_CREATURE_TYPES.contains(&"Skeleton")
        || def.types.contains(&CardType::Creature)
        || def.types.contains(&CardType::Kindred);
    if can_gain && !def.subtypes.iter().any(|s| s == "Skeleton") {
        def.subtypes.push("Skeleton".into());
    }
    def.abilities.clear();
    ob.def = Arc::new(def);
    if let Some(eot) = ob.until_end_of_turn_def.as_mut() {
        let ed = Arc::make_mut(eot);
        if can_gain && !ed.subtypes.iter().any(|s| s == "Skeleton") {
            ed.subtypes.push("Skeleton".into());
        }
        ed.abilities.clear();
    }
    ob.lost_all = 2;
    // Abilities already waiting or on the stack are independent of their source (113.7a).
    for t in Arc::make_mut(&mut game.stack).iter_mut().chain(game.pending.iter_mut()) {
        if t.card == o && t.ability.is_some() && t.def.is_none() {
            t.def = Some(old.clone());
        }
    }
    Some(())
}
