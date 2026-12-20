//! Wrath of the Skies: "You get X {E}, then you may pay any amount of {E}. Destroy each artifact, creature, and
//! enchantment with mana value less than or equal to the amount of {E} paid this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WrathOfTheSkies.WrathOfTheSkiesEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let x = cx.item.x;
    if x > 0 {
        add_energy(game, controller, x);
    }
    let total = energy(game, controller);
    let pay = if total <= 0 {
        0
    } else {
        let q = Query::Amount { min: 0, max: total };
        loop {
            match ask(game, d, controller, &q) {
                Answer::Int(n) if (0..=total).contains(&n) => break n,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    };
    if energy(game, controller) >= pay {
        if pay > 0 {
            add_energy(game, controller, -pay);
        }
        let targets: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| {
                !game.obj(p).phased_out
                    && (game.has_type(p, CardType::Artifact)
                        || game.has_type(p, CardType::Creature)
                        || game.has_type(p, CardType::Enchantment))
                    && game.obj(p).def.mana_value() as i32 <= pay
            })
            .collect();
        for p in targets {
            destroy(game, p);
        }
    }
    Some(())
}
