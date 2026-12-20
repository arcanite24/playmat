//! `ConditionalPreventionEffect(effect, FullPartyCondition.instance, text)`: delegates to a
//! wrapped `CardStatic` replacement/prevention handler while the controller has a full party
//! (Multiclass Baldric). `PreventAllDamageToSourceEffect` cases are handled directly by
//! `transpile.py`.

use super::*;

const EVENTS: &[EventType] = &[EventType::DamagePlayer, EventType::DamagePermanent];

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "ConditionalPreventionEffect",
    EVENTS,
    applies,
    replace,
)
.args(&["effect", "one_of:FullPartyCondition.instance", "text"])];

/// True when the controller controls a full party (4 creatures covering Cleric, Rogue, Warrior,
/// and Wizard).
fn full_party(game: &Game, cx: &StaticCx) -> bool {
    let mine: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == cx.controller && game.has_type(id, CardType::Creature)
        })
        .collect();
    game.party_size(&mine) >= 4
}

/// Extracts the inner `Hook::Replacement` handler and constructs a child `StaticCx` for it.
fn inner_replacement<'a>(cx: &'a StaticCx<'_>) -> Option<(&'static Replacement, StaticCx<'a>)> {
    let EffectDef::CardStatic { handler, args, effects, filters, abilities } = cx.effects.first()? else {
        return None;
    };
    let Hook::Replacement(r) = handler.hook() else {
        return None;
    };
    if r.replace_d.is_some() {
        return None;
    }
    let inner = StaticCx {
        source: cx.source,
        controller: cx.controller,
        timestamp: cx.timestamp,
        args,
        effects,
        filters,
        abilities,
        targets: cx.targets,
    };
    Some((r, inner))
}

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !full_party(game, cx) {
        return false;
    }
    let Some((r, inner)) = inner_replacement(cx) else {
        return false;
    };
    r.events.contains(&ev.kind) && (r.applies)(game, &inner, ev)
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some((r, inner)) = inner_replacement(cx) else {
        return false;
    };
    (r.replace)(game, &inner, ev)
}
