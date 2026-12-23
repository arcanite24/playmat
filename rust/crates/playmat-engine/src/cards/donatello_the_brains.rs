//! Donatello, the Brains: "If one or more tokens would be created under your control, those tokens plus a Mutagen token
//! are created instead."

use super::*;
use crate::card::TokenDef;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "DonatelloTheBrains.DonatelloTheBrainsReplacementEffect",
    &[EventType::CreateToken],
    applies,
    replace_d,
)];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller && ev.amount > 0
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, _ev: &mut Event) -> Option<bool> {
    let token: TokenDef = serde_json::from_value(serde_json::json!({
        "abilities": [{
            "class": "ActivateAsSorceryActivatedAbility",
            "cost": [
                {"class": "ManaCost", "cost": "{1}"},
                {"class": "TapSourceCost"},
                {"class": "SacrificeSourceCost"}
            ],
            "effects": [{
                "class": "AddCountersTargetEffect",
                "counter": {"amount": 1, "name": "+1/+1"}
            }],
            "rule": "{1}, {T}, Sacrifice this token: Put a +1/+1 counter on target creature. Activate only as a sorcery.",
            "targets": [{
                "class": "TargetPermanent",
                "filter": [{"p": "type", "t": "CREATURE"}]
            }]
        }],
        "class": "MutagenToken",
        "colors": [],
        "images": {"TMT": 1},
        "name": "Mutagen Token",
        "subtypes": ["Mutagen"],
        "types": ["ARTIFACT"]
    }))
    .ok()?;
    let token_def = Arc::new(token.card());
    let id = game.create_obj(token_def, cx.controller, Zone::Library);
    let o = game.obj_mut(id);
    o.token = true;
    o.trigger_order = (1 << 32) + id.0 as u64;
    enter_battlefield(game, d, id, cx.controller, false);
    if d.stopped() {
        return None;
    }
    Some(false)
}
