//! Redoubled Stormsinger: "Whenever this creature attacks, for each creature token you control that entered this
//! turn, create a tapped and attacking token that's a copy of that token. At the beginning of the next end step,
//! sacrifice those tokens."

use super::*;
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[Handler::effect("RedoubledStormsinger.RedoubledStormsingerEffect", apply)];

/// Creates a tapped and attacking token copy of each creature token you control that entered this turn, then queues
/// a delayed trigger to sacrifice them at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let turn = game.turn;
    let source_tokens: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            let o = game.obj(p);
            o.controller == you && o.token && o.entered_turn == turn && game.has_type(p, CardType::Creature)
        })
        .collect();
    let in_combat = game.active == Some(you)
        && matches!(
            game.step,
            Some(Step::DeclareAttackers | Step::DeclareBlockers | Step::FirstCombatDamage | Step::CombatDamage)
        );
    let mut made = Vec::new();
    for perm in source_tokens {
        let copies = token_copy_modified(game, d, perm, you, 1, &|_| {});
        if d.stopped() {
            return None;
        }
        for t in copies {
            if game.obj(t).zone != Zone::Battlefield {
                continue;
            }
            game.obj_mut(t).tapped = true;
            if in_combat {
                let (defender, pw) = choose_attack_defender(game, d, you)?;
                let o = game.obj_mut(t);
                o.attacking = Some(defender);
                o.attacking_pw = pw;
                join_combat(game, t);
            }
            made.push((t, game.obj(t).zcc));
        }
    }
    let delayed = Delayed {
        rule: "At the beginning of the next end step, that permanent's controller sacrifices it.".into(),
        sacrifice: made,
        warp_exile: Vec::new(),
        effects: Vec::new(),
        source_zcc: 0,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    Some(())
}
