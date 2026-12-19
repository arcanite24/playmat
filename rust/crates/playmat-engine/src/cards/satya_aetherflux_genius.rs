//! Satya, Aetherflux Genius: "Whenever Satya, Aetherflux Genius attacks, create a tapped and
//! attacking token that's a copy of up to one other target nontoken creature you control. You get
//! {E}{E}. At the beginning of the next end step, sacrifice that token unless you pay an amount of
//! {E} equal to its mana value."

use super::*;
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SatyaAetherfluxGenius.SatyaAetherfluxGeniusEffect", apply),
    Handler::effect("SatyaAetherfluxGenius.SatyaAetherfluxGeniusSacrificeEffect", sacrifice_apply),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut made = Vec::new();
    if let Some(of) = cx.obj(0) {
        if game.obj(of).zone == Zone::Battlefield {
            let def = game.obj(of).copiable();
            let count = token_copies(game, you, &def);
            for _ in 0..count {
                let token_def = made_token(game, you, def.clone());
                let id = game.create_obj(token_def, you, Zone::Library);
                {
                    let o = game.obj_mut(id);
                    o.token = true;
                    o.tapped = true;
                    o.trigger_order = (1 << 32) + id.0 as u64;
                }
                enter_battlefield(game, d, id, you, false);
                if game.obj(id).zone == Zone::Battlefield {
                    let defender = game.opponent(you);
                    let pw = choose_defender(game, d, you, defender)?;
                    {
                        let o = game.obj_mut(id);
                        o.tapped = true;
                        o.attacking = Some(defender);
                        o.attacking_pw = pw;
                    }
                    join_combat(game, id);
                }
                made.push(id);
            }
        }
    }
    add_energy(game, you, 2);
    let args: Vec<String> = made.into_iter().map(|t| format!("{}:{}", t.0, game.obj(t).zcc)).collect();
    let sac_effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardEffect",
        "handler": "SatyaAetherfluxGenius.SatyaAetherfluxGeniusSacrificeEffect",
        "args": args,
    }))
    .ok()?;
    let delayed = Delayed {
        rule: "At the beginning of the next end step, sacrifice that token unless you pay an amount of {E} equal to its mana value.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![sac_effect],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}

fn sacrifice_apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let permanents: Vec<ObjId> = cx
        .args
        .iter()
        .filter_map(|s| {
            let (id_s, zcc_s) = s.split_once(':')?;
            let id = ObjId(id_s.parse().ok()?);
            let zcc: u32 = zcc_s.parse().ok()?;
            let o = game.obj(id);
            (o.zone == Zone::Battlefield && o.zcc == zcc).then_some(id)
        })
        .collect();
    let mv: i32 = permanents.iter().map(|o| game.obj(*o).def.mana_value() as i32).sum();
    let paid = if energy(game, you) >= mv {
        let msg = format!("Pay {mv} {{E}}?");
        if choose_use(game, d, you, &msg)? {
            add_energy(game, you, -mv);
            true
        } else {
            false
        }
    } else {
        false
    };
    if !paid {
        for p in permanents {
            if game.obj(p).zone == Zone::Battlefield {
                sacrifice(game, p);
            }
        }
    }
    Some(())
}
