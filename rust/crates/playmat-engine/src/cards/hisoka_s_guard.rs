//! Hisoka's Guard: "You may choose not to untap Hisoka's Guard during your untap step. {1}{U}, {T}: Target creature
//! you control other than Hisoka's Guard has shroud for as long as Hisoka's Guard remains tapped."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "HisokasGuard.HisokasGuardGainAbilityTargetEffect",
    is_guarded,
    Layer::Ability(shroud),
)
.on_start(point)
.lasting()];

/// Saves the targeted creature and Hisoka's Guard with their zone-change counts when the ability resolves.
fn point(game: &mut Game, _: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let mut out = Vec::new();
    if let Some((Target::Obj(target), _)) = cx.targets.first() {
        out.push((Target::Obj(*target), game.obj(*target).zcc));
        out.push((Target::Obj(cx.source), game.obj(cx.source).zcc));
    }
    Some(out)
}

/// Matches the guarded creature while it and the same tapped Hisoka's Guard remain on the battlefield.
/// Note: `ResolvedStatic` is immutable during layer queries, so it does not discard permanently on untap.
fn is_guarded(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id)
        && game.obj(id).zone == Zone::Battlefield
        && cx.target_obj(game, 1).is_some_and(|s| game.obj(s).zone == Zone::Battlefield && game.obj(s).tapped)
}

/// Grants shroud in Layer 6.
fn shroud(_: &Game, _: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    vec![AbilityDef::ShroudAbility]
}
