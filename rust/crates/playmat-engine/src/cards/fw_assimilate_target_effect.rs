//! `AssimilateTargetEffect`: assimilate each targeted permanent or permanent card (Assimilate the Wounded, Borg
//! Queen, Perfection Manifest, Death Is Irrelevant, The Best of Both Worlds).
//!
//! 701.72a: For a permanent on the battlefield, gain control of it and put a +1/+1 counter on it; it becomes a Borg
//! artifact creature (losing all other creature types).
//! 701.72b: For a permanent card in another zone, put it onto the battlefield under your control with a +1/+1 counter
//! on it; it becomes a Borg artifact creature (losing all other creature types).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AssimilateTargetEffect", apply)];

fn record_assimilated(game: &mut Game, src: (ObjId, u32), perm: ObjId) {
    let perm_zcc = game.obj(perm).zcc;
    let key = format!("assimilated:{}:{}:{}", src.0 .0, src.1, perm_zcc);
    game.set_game_watch(&key, perm, 1);
}

fn make_borg_artifact_creature(game: &mut Game, id: ObjId) {
    let o = game.obj_mut(id);
    if o.printed_def.is_none() {
        o.printed_def = Some(o.def.clone());
    }
    let mut def = (*o.def).clone();
    if !def.types.contains(&CardType::Artifact) {
        def.types.push(CardType::Artifact);
    }
    if !def.types.contains(&CardType::Creature) {
        def.types.push(CardType::Creature);
    }
    def.all_creature_types = false;
    o.def = Arc::new(def);
    o.creature_types = Some(vec!["Borg".into()]);
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut permanents: Vec<ObjId> = Vec::new();
    let mut cards: Vec<ObjId> = Vec::new();

    // Walk all target groups so EachTargetPointer (Assimilate the Wounded) is handled as well as single targets.
    for t in cx.legal.iter().flat_map(|g| g.iter()) {
        let Target::Obj(id) = *t else { continue };
        if game.obj(id).zone == Zone::Battlefield {
            if !permanents.contains(&id) {
                permanents.push(id);
            }
        } else if !cards.contains(&id) {
            cards.push(id);
        }
    }

    if !permanents.is_empty() {
        for &perm in &permanents {
            if game.obj(perm).zone != Zone::Battlefield {
                continue;
            }
            let e = EffectDef::GainControlTargetEffect { duration: "Custom".into() };
            cx.run_on(game, d, &[e], vec![Target::Obj(perm)]);
            if d.stopped() {
                return None;
            }
            if game.obj(perm).zone == Zone::Battlefield {
                make_borg_artifact_creature(game, perm);
                record_assimilated(game, cx.source, perm);
            }
        }
        for &perm in &permanents {
            if game.obj(perm).zone == Zone::Battlefield {
                put_counters(game, perm, "+1/+1", 1, you);
            }
        }
    }

    if !cards.is_empty() {
        let zccs: Vec<(ObjId, u32)> = cards.iter().map(|&c| (c, game.obj(c).zcc)).collect();
        for &(card, zcc) in &zccs {
            game.enter_counters.push((card, zcc, 1));
        }
        for &(card, zcc) in &zccs {
            enter_battlefield(game, d, card, you, false);
            if d.stopped() {
                return None;
            }
            game.enter_counters.retain(|(o, z, _)| !(*o == card && *z == zcc));
            if game.obj(card).zone == Zone::Battlefield {
                make_borg_artifact_creature(game, card);
                record_assimilated(game, cx.source, card);
            }
        }
    }

    Some(())
}
