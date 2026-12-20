//! Determined Iteration: "At the beginning of combat on your turn, populate. The token created this way gains haste. Sacrifice it at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DeterminedIteration.DeterminedIterationEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let tokens: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            game.obj(o).token
                && game.obj(o).controller == controller
                && game.has_type(o, CardType::Creature)
        })
        .collect();
    if tokens.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, controller, &tokens, &tokens, 1, 1, &rule)?;
    let Some(&picked) = chosen.first() else {
        return Some(());
    };
    if log::kept(game) {
        log::inform(game, format!("Token selected for populate: {}", log::object(game, picked)));
    }
    let made = token_copy_with(game, d, picked, controller, None, false);
    if made.is_empty() {
        return Some(());
    }
    let mut refs = Vec::with_capacity(made.len());
    for &t in &made {
        let zcc = game.obj(t).zcc;
        Arc::make_mut(&mut game.grants).push(crate::state::Grant {
            target: t,
            zcc,
            ability: AbilityDef::HasteAbility,
            until_end_of_turn: false,
            until_turn_of: None,
        });
        refs.push((t, zcc));
    }
    let delayed = crate::state::Delayed {
        rule: "At the beginning of the next end step, sacrifice the token.".into(),
        sacrifice: refs,
        warp_exile: Vec::new(),
        effects: Vec::new(),
        source_zcc: 0,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step.push(StackItem {
        delayed: Some(Arc::new(delayed)),
        ..StackItem::spell(cx.source_id(), controller)
    });
    Some(())
}
