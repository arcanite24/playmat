//! Teferi's Realm: "At the beginning of each player's upkeep, that player chooses artifact, creature, land, or
//! non-Aura enchantment. All nontoken permanents of that type phase out."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TeferisRealm.TeferisRealmEffect", apply)];

/// Has the upkeep's player choose artifact, creature, land, or non-Aura enchantment, then phases out all nontoken
/// permanents of that type.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0).or(game.active) else { return Some(()) };
    let choices = vec![
        "Artifact".to_string(),
        "Creature".to_string(),
        "Land".to_string(),
        "Non-Aura enchantment".to_string(),
    ];
    let q = Query::Choice { message: "Phase out which kind of permanents?".into(), choices: choices.clone() };
    let chosen = loop {
        match ask(game, d, player, &q) {
            Answer::Text(t) if choices.contains(&t) => break t,
            Answer::Stop => return None,
            _ => {
                if d.stopped() {
                    return None;
                }
            }
        }
    };
    if log::kept(game) {
        log::inform(game, format!("{} chooses {chosen}s to phase out", log::player(player)));
    }
    let to_phase: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            let o = game.obj(p);
            if o.token || o.phased_out {
                return false;
            }
            match chosen.as_str() {
                "Artifact" => game.has_type(p, CardType::Artifact),
                "Creature" => game.has_type(p, CardType::Creature),
                "Land" => game.has_type(p, CardType::Land),
                "Non-Aura enchantment" => game.has_type(p, CardType::Enchantment) && !game.has_subtype(p, "Aura"),
                _ => false,
            }
        })
        .collect();
    for p in to_phase {
        if game.obj(p).zone == Zone::Battlefield && !game.obj(p).phased_out {
            phase_out(game, p);
        }
    }
    Some(())
}
