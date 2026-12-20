//! Disciple of Bolas: "When Disciple of Bolas enters the battlefield, sacrifice another creature. You gain X life and
//! draw X cards, where X is that creature's power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DiscipleOfBolas.DiscipleOfBolasEffect", apply)];

/// Chooses and sacrifices another creature the controller controls; if its power before leaving was positive, gains
/// that much life and draws that many cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&b| {
            b != src && !game.obj(b).phased_out && game.obj(b).controller == you && game.has_type(b, CardType::Creature)
        })
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &possible, &possible, 1, 1, "sacrifice another creature")?;
    let Some(&c) = chosen.first() else { return Some(()) };
    let power = game.power_toughness(c).0;
    sacrifice(game, c);
    if power > 0 {
        gain_life(game, you, power);
        draw(game, you, power as usize);
    }
    Some(())
}
