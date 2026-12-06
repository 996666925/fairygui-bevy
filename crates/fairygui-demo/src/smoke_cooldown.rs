//! Rendered native Cooldown playback, including both wrap points and disposal.
use super::*;
use crate::ui::cooldown::Main;
#[derive(Resource, Default)]
struct State {
    frame: u32,
    owner: Option<Entity>,
    since: u32,
    previous: Option<[f64; 2]>,
    wraps: [u32; 2],
    closing: bool,
    views: Vec<Entity>,
}
pub(super) fn install(app: &mut App) {
    app.init_resource::<State>()
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_millis(100),
        ))
        .add_systems(PreUpdate, drive);
}
fn drive(
    mut state: ResMut<State>,
    demo: Res<Demo>,
    assets: Res<AssetServer>,
    gui: GuiQuery,
    bound: Query<(), With<crate::cooldown_demo::Cooldown>>,
    existing: Query<()>,
    mut edit: GuiMut,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    state.frame += 1;
    assert!(state.frame < 450, "cooldown smoke timed out");
    if state.closing {
        if state.frame - state.since >= 5 {
            assert!(
                state
                    .views
                    .iter()
                    .all(|&entity| existing.get(entity).is_err())
            );
            println!(
                "demo smoke PASSED: generated Cooldown binding, native independent eased loops, icons, wrap points and disposal"
            );
            exit.write(AppExit::Success);
        }
        return;
    }
    let Some(owner) = state.owner else {
        if state.frame < 30 {
            return;
        }
        let Some(menu) = demo.menu_owner.filter(|&entity| gui.view(entity).is_some()) else {
            return;
        };
        edit.get_mut(menu).unwrap().set_visible(false);
        state.owner = Some(
            commands
                .spawn(
                    FairyGuiRoot::new(assets.load("ui/Cooldown.fui"), Main::ITEM_NAME)
                        .with_position(Vec2::new(80., 20.)),
                )
                .id(),
        );
        return;
    };
    if bound.get(owner).is_err() {
        return;
    }
    let Ok(binding) = Main::bind(&gui, owner) else {
        return;
    };
    let values = [binding.b0.entity(), binding.b1.entity()]
        .map(|entity| gui.progress(entity).unwrap().value());
    if let Some(previous) = state.previous {
        if values[0] < previous[0] {
            state.wraps[0] += 1;
        }
        if values[1] > previous[1] {
            state.wraps[1] += 1;
        }
    } else {
        state.since = state.frame;
    }
    state.previous = Some(values);
    let elapsed = state.frame - state.since;
    if elapsed == 25 {
        assert!(
            values[0] > 70. && values[0] < 80.,
            "first eased value {values:?}"
        );
        assert!(
            values[1] > 5. && values[1] < 6.2,
            "second eased value {values:?}"
        );
        for (entity, path) in [
            (binding.b0.entity(), "images/cooldown-k0.png"),
            (binding.b1.entity(), "images/cooldown-k1.png"),
        ] {
            let icon = gui.child_by_name(entity, "icon").unwrap();
            assert_eq!(gui.icon(icon), Some(path));
        }
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk("target/fairygui-demo-cooldown-native.png"));
    }
    if elapsed >= 110 {
        assert!(
            state.wraps[0] >= 2 && state.wraps[1] >= 1,
            "wraps {:?}",
            state.wraps
        );
        state.views = vec![
            binding.root.entity(),
            binding.b0.entity(),
            binding.b1.entity(),
        ];
        state.closing = true;
        state.since = state.frame;
        commands.entity(owner).despawn();
    }
}
