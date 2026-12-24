//! Shredder, Shadow Master: "Whenever Shredder attacks a player, for each other opponent, create a token that's a
//! copy of Shredder tapped and attacking that player, except it isn't legendary. Sacrifice those tokens at end of
//! combat. Whenever Shredder deals combat damage to a player, that player loses half their life, rounded up."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "ShredderShadowMaster.ShredderShadowMasterTriggeredAbility",
        "new AttacksTriggeredAbility(new ShredderShadowMasterEffect(), false)",
        attacks_a_player,
    ),
    Handler::effect("ShredderShadowMaster.ShredderShadowMasterEffect", apply),
];

/// Triggers only when Shredder attacks a player (not a planeswalker or battle).
fn attacks_a_player(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    let o = game.obj(t.card);
    o.zone == Zone::Battlefield && o.attacking.is_some() && o.attacking_pw.is_none()
}

/// Creates a non-legendary tapped and attacking token copy of Shredder for each other opponent and schedules their
/// sacrifice at end of combat.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(defending) = game.obj(src).attacking else {
        return Some(());
    };
    let mut tokens: Vec<(ObjId, u32)> = Vec::new();
    let mods = |def: &mut CardDef| {
        def.supertypes.retain(|s| s != "LEGENDARY");
    };
    for opp in game.opponents_of(you) {
        if opp == defending {
            continue;
        }
        let prev_tapped = game.entering_tapped;
        game.entering_tapped = true;
        let made = token_copy_modified(game, d, src, you, 1, &mods);
        game.entering_tapped = prev_tapped;
        if d.stopped() {
            return None;
        }
        for tok in made {
            if game.obj(tok).zone == Zone::Battlefield {
                let o = game.obj_mut(tok);
                o.tapped = true;
                o.attacking = Some(opp);
                o.attacking_pw = None;
                let zcc = o.zcc;
                join_combat(game, tok);
                tokens.push((tok, zcc));
            }
        }
    }
    if !tokens.is_empty() {
        let delayed = Delayed {
            rule: "Sacrifice those tokens at end of combat.".into(),
            sacrifice: tokens,
            warp_exile: Vec::new(),
            effects: Vec::new(),
            source_zcc: 0,
            fixed: Vec::new(),
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_end_of_combat.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    }
    Some(())
}
