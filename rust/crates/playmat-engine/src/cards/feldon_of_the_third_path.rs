//! Feldon of the Third Path: "{2}{R}, {T}: Create a token that's a copy of target creature card in your graveyard,
//! except it's an artifact in addition to its other types. It gains haste. Sacrifice it at the beginning of the next
//! end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FeldonOfTheThirdPath.FeldonOfTheThirdPathEffect", apply)];

/// Creates an artifact token copy with haste of the target creature card in the controller's graveyard and schedules a
/// delayed trigger to sacrifice each created token at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    let controller = cx.controller();
    let src = cx.source_id();
    let mut def = (*game.obj(card).copiable()).clone();
    if !def.types.contains(&CardType::Artifact) {
        def.types.push(CardType::Artifact);
    }
    if !def.abilities.contains(&AbilityDef::HasteAbility) {
        def.abilities.push(AbilityDef::HasteAbility);
    }
    let def = Arc::new(def);
    let mut made = Vec::new();
    for _ in 0..token_copies(game, controller, &def) {
        let token_def = made_token(game, controller, def.clone());
        let id = game.create_obj(token_def, controller, Zone::Library);
        let o = game.obj_mut(id);
        o.token = true;
        o.trigger_order = (1 << 32) + id.0 as u64;
        enter_battlefield(game, d, id, controller, false);
        made.push((id, game.obj(id).zcc));
    }
    for (tok_id, tok_zcc) in made {
        let delayed = Delayed {
            rule: "At the beginning of the next end step, Sacrifice the token at the beginning of the next end step.".into(),
            sacrifice: vec![(tok_id, tok_zcc)],
            warp_exile: Vec::new(),
            effects: Vec::new(),
            source_zcc: cx.source.1,
            fixed: Vec::new(),
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, controller) });
    }
    Some(())
}
