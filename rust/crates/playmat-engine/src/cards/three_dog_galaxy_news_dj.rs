//! Three Dog, Galaxy News DJ: "Whenever you attack, you may pay {2} and sacrifice an Aura attached to Three Dog,
//! Galaxy News DJ. When you sacrifice an Aura this way, for each other attacking creature you control, create a token
//! that's a copy of that Aura attached to that creature."

use super::*;
use crate::state::Delayed;

const TOKEN_EFFECT: &str = "ThreeDogGalaxyNewsDJ.ThreeDogGalaxyNewsDJTokenEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ThreeDogGalaxyNewsDJ.ThreeDogGalaxyNewsDJEffect", apply),
    Handler::effect(TOKEN_EFFECT, create_copies),
];

/// Offers to pay {2} and sacrifice an Aura attached to Three Dog; if paid, fires a reflexive trigger to create a
/// token copy of that Aura attached to each other attacking creature you control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let auras: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            !game.obj(id).phased_out
                && game.obj(id).controller == you
                && game.attached(id) == Some(src)
                && game.has_subtype(id, "Aura")
        })
        .collect();
    if auras.is_empty() {
        return Some(());
    }
    if !choose_use(game, d, you, "Pay {2} and sacrifice an Aura?")? {
        return Some(());
    }
    let before = game.clone();
    let mana_cost = ManaCost { generic: 2, ..Default::default() };
    if !pay_mana(game, d, you, &mana_cost) {
        *game = before;
        return Some(());
    }
    let Some(chosen) = choose_cards(game, d, you, &auras, &auras, 1, 1, "Aura attached to this creature") else {
        *game = before;
        return None;
    };
    let Some(&sac_aura) = chosen.first() else {
        *game = before;
        return Some(());
    };
    if game.obj(sac_aura).zone != Zone::Battlefield {
        *game = before;
        return Some(());
    }
    let before_zcc = game.obj(sac_aura).zcc;
    sacrifice(game, sac_aura);
    if game.obj(sac_aura).zone == Zone::Battlefield && game.obj(sac_aura).zcc == before_zcc {
        *game = before;
        return Some(());
    }
    let sac_zcc = game.obj(sac_aura).zcc;
    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": TOKEN_EFFECT})).ok()?;
    let delayed = Delayed {
        rule: "for each other attacking creature you control, create a token that's a copy of that Aura attached to that creature.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![effect],
        source_zcc: cx.source.1,
        fixed: vec![(sac_aura, sac_zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    Some(())
}

/// For each other attacking creature the controller controls, creates a token copy of the sacrificed Aura attached
/// to that creature.
fn create_copies(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(aura) = cx.obj(0) else { return Some(()) };
    let def = game.obj(aura).copiable();
    let attackers: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            id != src
                && !game.obj(id).phased_out
                && game.obj(id).controller == you
                && game.has_type(id, CardType::Creature)
                && (game.obj(id).attacking.is_some() || game.obj(id).attacking_pw.is_some())
        })
        .collect();
    for attacker in attackers {
        if game.obj(attacker).zone != Zone::Battlefield {
            continue;
        }
        let target_zcc = game.obj(attacker).zcc;
        for _ in 0..token_copies(game, you, &def) {
            let token_def = made_token(game, you, def.clone());
            let tok = game.create_obj(token_def, you, Zone::Library);
            let o = game.obj_mut(tok);
            o.token = true;
            o.trigger_order = (1 << 32) + tok.0 as u64;
            game.attach_entering = Some((tok, attacker, target_zcc));
            enter_battlefield(game, d, tok, you, false);
            if game.attach_entering.is_some_and(|(a, _, _)| a == tok) {
                game.attach_entering = None;
            }
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
