//! Emperor of Bones: "Whenever one or more +1/+1 counters are put on Emperor of Bones, put a creature card exiled
//! with Emperor of Bones onto the battlefield under your control with a finality counter on it. It gains haste.
//! Sacrifice it at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EmperorOfBones.EmperorOfBonesEffect", apply)];

/// Chooses a creature card exiled with Emperor of Bones, puts it onto the battlefield under the controller's control
/// with a finality counter and haste, and schedules it to be sacrificed at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let eligible: Vec<ObjId> = game
        .exiled_for_source
        .iter()
        .copied()
        .filter(|&(s, z, c)| {
            s == src && z == zcc && game.obj(c).zone == Zone::Exile && game.has_type(c, CardType::Creature)
        })
        .map(|(_, _, c)| c)
        .collect();
    if eligible.is_empty() {
        return Some(());
    }
    let Some(card) = choose_cards(game, d, you, &eligible, &eligible, 1, 1, "")?.first().copied() else {
        return Some(());
    };
    enter_battlefield(game, d, card, you, false);
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone != Zone::Battlefield {
        return Some(());
    }
    add_counters_by(game, card, "finality", 1, Some(you));
    let card_zcc = game.obj(card).zcc;
    Arc::make_mut(&mut game.grants).push(crate::state::Grant {
        target: card,
        zcc: card_zcc,
        ability: AbilityDef::HasteAbility,
        until_end_of_turn: false,
        until_turn_of: None,
    });
    let delayed = Delayed {
        rule: "At the beginning of the next end step, sacrifice it.".into(),
        sacrifice: vec![(card, card_zcc)],
        warp_exile: Vec::new(),
        effects: Vec::new(),
        source_zcc: zcc,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    Some(())
}
