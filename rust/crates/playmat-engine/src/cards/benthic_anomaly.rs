//! Benthic Anomaly: "When you cast this spell, for each opponent, choose a creature that player controls. Create a
//! token that's a copy of one of those creatures, except its power is equal to the total power of those creatures, its
//! toughness is equal to the total toughness of those creatures, and it's a colorless Eldrazi creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BenthicAnomaly.BenthicAnomalyEffect", apply)];

/// Chooses one creature controlled by each opponent (not targeting), picks one of those chosen creatures to copy, and
/// creates a colorless Eldrazi token copy with combined power and toughness.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut chosen: Vec<ObjId> = Vec::new();
    for opp in game.opponents_of(you) {
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| {
                !game.obj(p).phased_out && game.obj(p).controller == opp && game.has_type(p, CardType::Creature)
            })
            .collect();
        if creatures.is_empty() {
            continue;
        }
        let rule = format!("creature controlled by {}", log::player(opp));
        let picked = choose_cards(game, d, you, &creatures, &creatures, 1, 1, &rule)?;
        if let Some(&c) = picked.first() {
            if !chosen.contains(&c) {
                chosen.push(c);
            }
        }
    }
    let to_copy = match chosen.len() {
        0 => return Some(()),
        1 => chosen[0],
        _ => {
            let picked = choose_cards(game, d, you, &chosen, &chosen, 1, 1, "a creature to create a copy of")?;
            let Some(&c) = picked.first() else { return Some(()) };
            c
        }
    };
    let mut total_power = 0;
    let mut total_toughness = 0;
    for &c in &chosen {
        let (p, t) = game.power_toughness(c);
        total_power += p;
        total_toughness += t;
    }
    token_copy_modified(game, d, to_copy, you, 1, &|def: &mut CardDef| {
        def.remove_pt_cda();
        def.power = total_power;
        def.toughness = total_toughness;
        def.colors.clear();
        def.subtypes = vec!["Eldrazi".into()];
    });
    if d.stopped() {
        return None;
    }
    Some(())
}
