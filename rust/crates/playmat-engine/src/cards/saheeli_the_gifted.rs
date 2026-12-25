//! Saheeli, the Gifted: "+1: The next spell you cast this turn costs {1} less to cast for each artifact you control
//! as you cast it. -7: For each artifact you control, create a token that's a copy of it. Those tokens gain haste.
//! Exile those tokens at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::cost("SaheeliTheGifted.SaheeliTheGiftedCostReductionEffect", CostKind::Reduce, applies, apply_cost)
        .on_start(save_spell_count),
    Handler::effect("SaheeliTheGifted.SaheeliTheGiftedTokenEffect", apply_tokens),
];

fn save_spell_count(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let count = game.watch.spells.iter().filter(|s| s.caster == cx.controller).count() as i32;
    cx.set_left(game, count);
    Some(Vec::new())
}

fn applies(game: &Game, cx: &StaticCx, cost: &CostCx) -> bool {
    if cost.ability.is_some() || cost.seat != cx.controller {
        return false;
    }
    let saved = cx.left(game, 0);
    let current = game.watch.spells.iter().filter(|s| s.caster == cx.controller).count() as i32;
    current <= saved
}

fn apply_cost(game: &Game, cx: &StaticCx, _cost: &CostCx, mana: &mut ManaCost) {
    let artifacts = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            !game.obj(id).phased_out
                && game.obj(id).controller == cx.controller
                && game.has_type(id, CardType::Artifact)
        })
        .count() as u32;
    mana.generic = mana.generic.saturating_sub(artifacts);
}

fn apply_tokens(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let artifacts: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            !game.obj(id).phased_out && game.obj(id).controller == you && game.has_type(id, CardType::Artifact)
        })
        .collect();
    let first = game.objs.len();
    for art in artifacts {
        if game.obj(art).zone != Zone::Battlefield {
            continue;
        }
        let e = EffectDef::CreateTokenCopyTargetEffect {
            number: None,
            becomes_artifact: false,
            not_legendary: false,
            add_types: Vec::new(),
            haste: true,
            flying: false,
            power: None,
            toughness: None,
            only_subtype: None,
            add_subtypes: Vec::new(),
            only_color: Vec::new(),
            abilities: Vec::new(),
            legendary: false,
            tapped: false,
            attacking: false,
        };
        cx.run_on(game, d, &[e], vec![Target::Obj(art)]);
        if d.stopped() {
            return None;
        }
    }
    let made: Vec<ObjId> = (first..game.objs.len())
        .map(|i| ObjId(i as u32))
        .filter(|&o| game.obj(o).token && game.obj(o).zone == Zone::Battlefield)
        .collect();
    if !made.is_empty() {
        remove_tokens_at_next_end_step(game, &made, cx.source_id(), you, true);
    }
    Some(())
}
