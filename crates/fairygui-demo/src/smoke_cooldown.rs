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
    control_step: u8,
    paused_value: f64,
    views: Vec<Entity>,
}
#[derive(Resource, Default)]
struct Finished(u32);
fn finished(event: On<GuiTweenComplete>, gui: GuiQuery, mut count: ResMut<Finished>) {
    assert_eq!(event.property, GuiTweenProperty::Progress);
    assert!(gui.tween(event.entity, event.property).is_none());
    count.0 += 1;
}
pub(super) fn install(app: &mut App) {
    app.init_resource::<State>()
        .init_resource::<Finished>()
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_millis(100),
        ))
        .add_systems(PreUpdate, drive);
}
fn drive(
    mut state: ResMut<State>,
    demo: Res<Demo>,
    assets: Res<AssetServer>,
    finished_count: Res<Finished>,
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
                "demo smoke PASSED: generated Cooldown binding, native eased loops, live pause/resume/seek/speed/finish, projected snapshots, icons and disposal"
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
                    GuiView::from_package(assets.load("ui/Cooldown.fui"), Main::ITEM_NAME)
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
        commands.entity(binding.b0.entity()).observe(finished);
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
    match state.control_step {
        0 if elapsed >= 110 => {
            assert!(
                state.wraps[0] >= 2 && state.wraps[1] >= 1,
                "wraps {:?}",
                state.wraps
            );
            state.paused_value = values[0];
            let mut tween = edit
                .tween_mut(binding.b0.entity(), GuiTweenProperty::Progress)
                .unwrap();
            assert!(tween.set_paused(true));
            state.control_step = 1;
            state.since = state.frame;
        }
        1 if elapsed >= 8 => {
            assert_eq!(values[0], state.paused_value);
            assert!(
                gui.tween(binding.b0.entity(), GuiTweenProperty::Progress)
                    .unwrap()
                    .is_paused()
            );
            let mut tween = edit
                .tween_mut(binding.b0.entity(), GuiTweenProperty::Progress)
                .unwrap();
            assert!(tween.seek(2.5));
            assert_eq!(tween.state().unwrap().value().x, 75.);
            assert!(tween.set_time_scale(2.));
            assert!(tween.set_paused(false));
            state.control_step = 2;
            state.since = state.frame;
        }
        2 if elapsed >= 8 => {
            assert!(
                gui.tween(binding.b0.entity(), GuiTweenProperty::Progress)
                    .unwrap()
                    .elapsed()
                    > 3.8
            );
            assert_eq!(
                gui.tween(binding.b0.entity(), GuiTweenProperty::Progress)
                    .unwrap()
                    .time_scale(),
                2.
            );
            assert!(
                edit.tween_mut(binding.b0.entity(), GuiTweenProperty::Progress)
                    .unwrap()
                    .finish()
            );
            state.control_step = 3;
            state.since = state.frame;
        }
        3 if elapsed >= 4 => {
            assert_eq!(finished_count.0, 1);
            assert!(
                gui.tween(binding.b0.entity(), GuiTweenProperty::Progress)
                    .is_none()
            );
            assert!(
                gui.tween(binding.b1.entity(), GuiTweenProperty::Progress)
                    .is_some()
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
        _ => {}
    }
}
