//! Gutter Grime: "Whenever a nontoken creature you control dies, put a slime counter on Gutter Grime, then create a
//! green Ooze creature token with 'This creature's power and toughness are each equal to the number of slime counters
//! on Gutter Grime.'"

use super::*;
use crate::card::TokenDef;
use crate::state::ResolvedStatic;

const TOKEN_PT: &str = "GutterGrime.GutterGrimeTokenPtEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("GutterGrime.GutterGrimeEffect", apply),
    Handler::continuous(TOKEN_PT, is_token, Layer::SetPt(slime_pt)),
];

/// Creates a green Ooze creature token whose power and toughness equal the number of slime counters on this Gutter
/// Grime permanent.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, src_zcc) = cx.source;
    let token = TokenDef {
        name: "Ooze Token".into(),
        class: "mage.game.permanent.token.GutterGrimeToken".into(),
        types: vec![CardType::Creature],
        colors: vec![Color::G],
        subtypes: vec!["Ooze".into()],
        power: 0,
        toughness: 0,
        ..Default::default()
    };
    let handler: StaticHandler = serde_json::from_value(serde_json::json!(TOKEN_PT)).ok()?;
    let effect = EffectDef::CardStatic {
        handler,
        args: Vec::new(),
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    let base_def = Arc::new(token.card());
    let count = token_copies(game, you, &base_def);
    for _ in 0..count {
        let token_def = made_token(game, you, base_def.clone());
        let id = game.create_obj(token_def, you, Zone::Library);
        let next_zcc = game.obj(id).zcc + 1;
        let ts = game.timestamp();
        game.card_statics.push(ResolvedStatic {
            effect: effect.clone(),
            source: src,
            controller: you,
            timestamp: ts,
            targets: vec![(Target::Obj(id), next_zcc), (Target::Obj(src), src_zcc)],
            until_turn_of: None,
            lasting: true,
        });
        let o = game.obj_mut(id);
        o.token = true;
        o.trigger_order = (1 << 32) + id.0 as u64;
        enter_battlefield(game, d, id, you, false);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}

/// Applies to the created Ooze token while it stays on the battlefield with the matching zone-change count.
fn is_token(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && cx.target_obj(game, 0) == Some(id)
}

/// Power and toughness equal to the number of slime counters on the linked Gutter Grime permanent (layer 7b).
fn slime_pt(game: &Game, cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    let n = cx
        .target_obj(game, 1)
        .filter(|&s| game.obj(s).zone == Zone::Battlefield)
        .map_or(0, |s| game.obj(s).counter("slime"));
    (n, n)
}
