//! Phantom Steed: "Whenever Phantom Steed attacks, create a tapped and attacking token that's a copy of the exiled
//! creature, except it's an Illusion in addition to its other types. Sacrifice that token at end of combat."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PhantomSteed.PhantomSteedEffect", apply)];

/// Creates a tapped and attacking token copy of each non-token card exiled by this permanent, adding the Illusion
/// subtype, and exiles each token at end of combat (matching XMage's `ExileTargetEffect`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let exiled: Vec<ObjId> = game
        .exiled_until_leaves
        .iter()
        .filter(|(s, z, c)| *s == src && *z == zcc && game.obj(*c).zone == Zone::Exile && !game.obj(*c).token)
        .map(|(_, _, c)| *c)
        .collect();
    if exiled.is_empty() {
        return Some(());
    }
    for card in exiled {
        let made = token_copy_modified(game, d, card, you, 1, &|def: &mut CardDef| {
            if !def.subtypes.iter().any(|s| s == "Illusion") {
                def.subtypes.push("Illusion".into());
            }
        });
        if d.stopped() {
            return None;
        }
        for t in made {
            if game.obj(t).zone != Zone::Battlefield {
                continue;
            }
            let defender = game.opponent(you);
            let pw = choose_defender(game, d, you, defender)?;
            let o = game.obj_mut(t);
            o.tapped = true;
            o.attacking = Some(defender);
            o.attacking_pw = pw;
            join_combat(game, t);
            let delayed = Delayed {
                rule: "At end of combat, Sacrifice that token at end of combat".into(),
                sacrifice: Vec::new(),
                warp_exile: Vec::new(),
                effects: vec![EffectDef::ExileTargetEffect],
                source_zcc: zcc,
                fixed: vec![(t, game.obj(t).zcc)],
                return_tapped: Vec::new(),
                targets: Vec::new(),
                condition: None,
            };
            game.at_end_of_combat
                .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
        }
    }
    Some(())
}
