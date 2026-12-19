//! Loki, the Deceiver: "Whenever Loki attacks, create a tapped and attacking token that's a copy of another target
//! Villain you control, except it isn't legendary and it's an Illusion in addition to its other types. Sacrifice that
//! token at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LokiTheDeceiver.LokiTheDeceiverEffect", apply)];

/// Creates a tapped and attacking nonlegendary Illusion token copy of the targeted Villain, and sacrifices it at the
/// beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    let you = cx.controller();
    let mods = |def: &mut CardDef| {
        def.supertypes.retain(|s| s != "LEGENDARY");
        if (def.types.contains(&CardType::Creature) || def.types.contains(&CardType::Kindred))
            && !def.subtypes.iter().any(|s| s == "Illusion")
        {
            def.subtypes.push("Illusion".into());
        }
    };
    let made = token_copy_modified(game, d, target, you, 1, &mods);
    for &t in &made {
        if game.obj(t).zone != Zone::Battlefield {
            continue;
        }
        game.obj_mut(t).tapped = true;
        if game.active == Some(you) {
            let defender = game.opponent(you);
            let pw = choose_defender(game, d, you, defender)?;
            let o = game.obj_mut(t);
            o.attacking = Some(defender);
            o.attacking_pw = pw;
            join_combat(game, t);
        }
    }
    if !made.is_empty() {
        let them: Vec<(ObjId, u32)> = made.iter().map(|t| (*t, game.obj(*t).zcc)).collect();
        let rule = if them.len() == 1 {
            "At the beginning of the next end step, sacrifice that token.".to_string()
        } else {
            "At the beginning of the next end step, sacrifice those tokens.".to_string()
        };
        let delayed = Delayed {
            rule,
            sacrifice: them,
            warp_exile: Vec::new(),
            effects: Vec::new(),
            source_zcc: cx.source.1,
            fixed: Vec::new(),
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    }
    Some(())
}
