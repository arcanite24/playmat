//! Geralf, the Fleshwright: "Whenever you cast a spell during your turn other than your first spell that turn,
//! create a 2/2 blue and black Zombie Rogue creature token. Whenever a Zombie you control enters, put a +1/+1 counter
//! on it for each other Zombie that entered the battlefield under your control this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "GeralfTheFleshwright.GeralfTheFleshwrightTriggeredAbility",
        "new SpellCastControllerTriggeredAbility(new CreateTokenEffect(new ZombieRogueToken()), StaticFilters.FILTER_SPELL_A, false)",
        second_or_later_your_turn,
    ),
    Handler::effect("GeralfTheFleshwright.GeralfTheFleshwrightEffect", put_counters),
    Handler::value("GeralfTheFleshwright.GeralfTheFleshwrightValue", zombies_entered_value),
];

/// `SpellsCastWatcher`: active player's second or later spell cast this turn.
fn second_or_later_your_turn(game: &Game, item: &StackItem) -> bool {
    game.active == Some(item.controller) && game.player(item.controller).spells_cast > 1
}

/// Checks whether a permanent that entered this turn is a Zombie (current subtypes if still on the battlefield with
/// the same zone-change count, else printed subtypes / changeling).
fn is_zombie(game: &Game, id: ObjId, zcc: u32) -> bool {
    let o = game.obj(id);
    if o.zone == Zone::Battlefield && o.zcc == zcc {
        game.has_subtype(id, "Zombie")
    } else {
        o.def.subtypes.iter().any(|s| s == "Zombie") || o.def.all_creature_types
    }
}

fn zombies_entered_this_turn(game: &Game, controller: Seat, exclude: Option<(ObjId, u32)>) -> i32 {
    game.watch
        .entered_permanents
        .iter()
        .filter(|(id, zcc, c)| {
            *c == controller
                && !exclude.is_some_and(|(t, tz)| *id == t && *zcc == tz)
                && is_zombie(game, *id, *zcc)
        })
        .count() as i32
}

fn zombies_entered_value(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    zombies_entered_this_turn(game, you, None)
}

fn put_counters(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let target_zcc = game.obj(target).zcc;
    let count = zombies_entered_this_turn(game, cx.controller(), Some((target, target_zcc)));
    if count > 0 {
        add_counters_by(game, target, "+1/+1", count, Some(cx.controller()));
    }
    Some(())
}
