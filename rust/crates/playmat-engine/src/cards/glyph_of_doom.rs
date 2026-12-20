//! Glyph of Doom: "Choose target Wall creature. At this turn's next end of combat, destroy all creatures that were
//! blocked by that creature this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("GlyphOfDoom.GlyphOfDoomCreateDelayedTriggeredAbilityEffect", apply),
    Handler::effect("GlyphOfDoom.GlyphOfDoomEffect", apply_destroy),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    let target_zcc = game.obj(target).zcc;
    let effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardEffect",
        "handler": "GlyphOfDoom.GlyphOfDoomEffect",
        "args": [target.0.to_string(), target_zcc.to_string()],
    }))
    .ok()?;
    let delayed = crate::state::Delayed {
        rule: "At this turn's next end of combat, destroy all creatures that were blocked by that creature this turn"
            .to_string(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![effect],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_end_of_combat
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), cx.controller()) });
    Some(())
}

fn apply_destroy(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let wall_id = ObjId(cx.arg_int(0)? as u32);
    let wall_zcc = cx.arg_int(1)? as u32;
    let mut to_destroy = Vec::new();
    for creature in game.battlefield.iter().copied().collect::<Vec<_>>() {
        if creature == wall_id || !game.has_type(creature, CardType::Creature) {
            continue;
        }
        let cz = game.obj(creature).zcc;
        if game.watch.blocks.contains(&((wall_id, wall_zcc), (creature, cz))) {
            to_destroy.push(creature);
        }
    }
    for creature in to_destroy {
        destroy(game, creature);
    }
    Some(())
}
