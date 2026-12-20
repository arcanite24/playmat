//! Acidic Soil: "Acidic Soil deals damage to each player equal to the number of lands they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AcidicSoil.AcidicSoilEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let seats = game.seats();
    let counts: Vec<(Seat, i32)> = (0..seats)
        .map(|k| (cx.controller() + k) % seats)
        .filter(|s| !game.player(*s).lost)
        .map(|s| {
            let n = game
                .battlefield
                .iter()
                .filter(|o| {
                    let obj = game.obj(**o);
                    obj.controller == s && !obj.phased_out && game.has_type(**o, CardType::Land)
                })
                .count() as i32;
            (s, n)
        })
        .collect();
    for (s, amount) in counts {
        if amount > 0 {
            deal_damage(game, cx.source_id(), Target::Player(s), amount, false);
        }
    }
    Some(())
}
