//! Bazaar of Wonders: "When Bazaar of Wonders enters, exile all cards from all graveyards. Whenever a player casts
//! a spell, counter it if a card with the same name is in a graveyard or a nontoken permanent with the same name is
//! on the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BazaarOfWonders.BazaarOfWondersEffect", apply)];

/// Counters the triggered spell if a nontoken permanent with the same name is on the battlefield or a card with the
/// same name is in any player's graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let spell = cx.obj(0)?;
    if game.obj(spell).zone != Zone::Stack {
        return Some(());
    }
    let spell_name = game.obj(spell).name().to_string();
    if spell_name.is_empty() {
        return Some(());
    }
    let same_on_battlefield = game.battlefield.iter().any(|p| {
        let o = game.obj(*p);
        !o.token && !o.face_down && o.name() == spell_name
    });
    let same_in_graveyard = if same_on_battlefield {
        false
    } else {
        let you = cx.controller();
        let seats = game.seats();
        (0..seats).any(|k| {
            let p = (you + k) % seats;
            if game.player(p).lost {
                return false;
            }
            game.player(p).graveyard.iter().any(|c| game.obj(*c).name() == spell_name)
        })
    };
    if same_on_battlefield || same_in_graveyard {
        cx.run_on(game, d, &[EffectDef::CounterTargetEffect], vec![Target::Obj(spell)]);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
