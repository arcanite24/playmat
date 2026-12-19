//! Mirror Match: "For each creature attacking you or a planeswalker you control, create a token that's a copy of that
//! creature blocking that creature. Exile those tokens at end of combat."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MirrorMatch.MirrorMatchEffect", apply)];

/// Copies each creature attacking you or a planeswalker you control, has each creature copy block its original, and
/// schedules a delayed trigger to exile those tokens at end of combat.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let targets: Vec<(ObjId, u32)> = attackers(game)
        .into_iter()
        .filter(|&a| game.obj(a).zone == Zone::Battlefield && game.obj(a).attacking == Some(you))
        .map(|a| (a, game.obj(a).zcc))
        .collect();
    for (attacker, a_zcc) in targets {
        let made = token_copy_modified(game, d, attacker, you, 1, &|_: &mut CardDef| {});
        if d.stopped() {
            return None;
        }
        let group_open = game.obj(attacker).zone == Zone::Battlefield
            && game.obj(attacker).zcc == a_zcc
            && game.obj(attacker).attacking.is_some()
            && game.combat_groups.iter().any(|g| g.attacker == attacker && g.left.is_none());
        if !group_open {
            continue;
        }
        let mut fixed = Vec::new();
        for t in made {
            if game.obj(t).zone != Zone::Battlefield {
                continue;
            }
            if game.has_type(t, CardType::Creature) && !game.obj(t).blocking.contains(&attacker) {
                game.obj_mut(t).blocking.push(attacker);
                game.obj_mut(t).blocks += 1;
                note(game, EventKind::Block, Some(you), Some(t), Some(Target::Obj(attacker)), 0);
                let by = &mut game.obj_mut(attacker).blocked_by;
                by.retain(|x| *x != t);
                by.push(t);
                game.obj_mut(attacker).blocked = true;
            }
            fixed.push((t, game.obj(t).zcc));
        }
        if !fixed.is_empty() {
            let delayed = Delayed {
                rule: "At end of combat, Exile those tokens at end of combat.".into(),
                sacrifice: Vec::new(),
                warp_exile: Vec::new(),
                effects: vec![EffectDef::ExileTargetEffect],
                source_zcc: cx.source.1,
                fixed,
                return_tapped: Vec::new(),
                targets: Vec::new(),
                condition: None,
            };
            game.at_end_of_combat.push(StackItem {
                delayed: Some(Arc::new(delayed)),
                ..StackItem::spell(src, you)
            });
        }
    }
    Some(())
}
