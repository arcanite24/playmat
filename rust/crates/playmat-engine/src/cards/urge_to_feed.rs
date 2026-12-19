//! Urge to Feed: "Target creature gets -3/-3 until end of turn. You may tap any number of untapped Vampire creatures
//! you control. If you do, put a +1/+1 counter on each of those Vampires."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("UrgeToFeed.UrgeToFeedEffect", apply)];

/// Lets the controller choose any number of untapped Vampire creatures they control, taps each chosen creature, and
/// puts a +1/+1 counter on each of them.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let vampires: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            game.obj(p).controller == you
                && !game.obj(p).tapped
                && game.has_type(p, CardType::Creature)
                && game.has_subtype(p, "Vampire")
        })
        .collect();
    let chosen = choose_cards(
        game,
        d,
        you,
        &vampires,
        &vampires,
        0,
        usize::MAX,
        "Untapped Vampire creatures you control",
    )?;
    for v in chosen {
        if game.obj(v).zone == Zone::Battlefield {
            tap(game, v);
            add_counters_by(game, v, "+1/+1", 1, Some(you));
        }
    }
    Some(())
}
