use crate::{movie::MovieClipPlayer, prelude::*};
use bevy::prelude::*;

fn view(app: &App, owner: Entity) -> Entity {
    app.world().get::<GuiRootView>(owner).unwrap().0
}
fn object(app: &App, owner: Entity) -> crate::core::GObjectId {
    app.world().get::<GuiRootInstance>(owner).unwrap().object
}
fn player(app: &App, owner: Entity) -> &MovieClipPlayer {
    app.world()
        .get::<MovieClipPlayer>(view(app, owner))
        .unwrap()
}
fn clip(count: usize) -> crate::core::package::MovieClipData {
    use crate::core::package::{MovieClipData, MovieFrame};
    MovieClipData {
        interval: 125,
        swing: true,
        repeat_delay: 250,
        frames: (0..count)
            .map(|_| MovieFrame {
                add_delay: 0,
                sprite_id: None,
                texture: None,
            })
            .collect(),
    }
}
fn app() -> (App, Entity, Entity) {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        FairyGuiPlugin,
    ))
    .init_resource::<ButtonInput<MouseButton>>()
    .add_message::<bevy::input::mouse::MouseWheel>()
    .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::ZERO,
    ));
    let source = app
        .world_mut()
        .spawn(FairyGuiRoot::from_type(ObjectType::MovieClip))
        .id();
    let target = app
        .world_mut()
        .spawn(FairyGuiRoot::from_type(ObjectType::MovieClip))
        .id();
    app.update();
    for owner in [source, target] {
        let entity = view(&app, owner);
        app.world_mut()
            .entity_mut(entity)
            .insert(MovieClipPlayer::new(&clip(4), 0, true).unwrap());
    }
    app.update();
    (app, source, target)
}

#[test]
fn phase_copy_preserves_fractional_time_direction_speed_and_finite_completion() {
    #[derive(Resource, Default)]
    struct Completed(Vec<Entity>);
    let (mut app, source, target) = app();
    app.init_resource::<Completed>();
    let (source_view, target_view) = (view(&app, source), view(&app, target));
    {
        let mut source = app
            .world_mut()
            .get_mut::<MovieClipPlayer>(source_view)
            .unwrap();
        source.advance_time(0.5); // Swing is now travelling backward at frame 2.
        source.advance(0.0625); // Keep half a frame of elapsed time.
        assert_eq!(source.frame(), 2);
    }
    let source_object = object(&app, source);
    app.world_mut()
        .non_send_mut::<GuiRuntime>()
        .store_mut()
        .report_animation_frame(source_object, 2);
    app.world_mut()
        .get_mut::<MovieClipPlayer>(target_view)
        .unwrap()
        .set_play_settings(GuiAnimationPlaySettings {
            start: 1,
            end: 2,
            times: 1,
            end_at: 3,
        });
    let target_object = object(&app, target);
    app.world_mut()
        .non_send_mut::<GuiRuntime>()
        .store_mut()
        .report_animation_frame(target_object, 1);
    {
        let mut target = app
            .world_mut()
            .get_mut::<GuiAnimationState>(target_view)
            .unwrap();
        target.playing = false;
        target.time_scale = 2.;
    }
    app.world_mut().entity_mut(target_view).observe(
        |event: On<GuiAnimationComplete>, mut seen: ResMut<Completed>| seen.0.push(event.entity),
    );
    assert!(
        app.world_mut()
            .gui_sync_animation_status(target, source_view)
    );
    assert_eq!(player(&app, target).frame(), 2);
    assert!(!player(&app, target).is_playing());
    assert_eq!(player(&app, target).time_scale(), 2.);
    app.update();
    assert_eq!(super::tests::state(&mut app, target).frame(), 2);
    app.world_mut()
        .get_mut::<GuiAnimationState>(target_view)
        .unwrap()
        .playing = true;
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f32(0.03125),
    ));
    app.update();
    assert_eq!(
        player(&app, target).frame(),
        1,
        "copied half-frame time and reverse direction must both survive"
    );
    for _ in 0..30 {
        app.update();
    }
    let current = super::tests::state(&mut app, target);
    assert!(current.is_ended());
    assert!(current.is_playing());
    assert_eq!(
        current.frame(),
        3,
        "target retains its own finite range and end_at"
    );
    assert_eq!(app.world().resource::<Completed>().0, [target_view]);
}

#[test]
fn pending_owner_and_view_writes_are_consumed_once_across_separate_calls() {
    let (mut app, source, target) = app();
    app.world_mut()
        .entity_mut(source)
        .insert(GuiAnimationState::new(false, 3, 1.));
    app.world_mut()
        .entity_mut(target)
        .insert(GuiAnimationState::new(false, 1, 2.));
    assert!(app.world_mut().gui_sync_animation_status(target, source));
    assert_eq!(player(&app, source).frame(), 3);
    assert_eq!(player(&app, target).frame(), 3);
    app.world_mut()
        .gui_mut(source)
        .unwrap()
        .set_animation_frame(1);
    let (source_view, target_view) = (view(&app, source), view(&app, target));
    assert!(
        app.world_mut()
            .gui_sync_animation_status(target_view, source_view)
    );
    assert_eq!(
        player(&app, source).frame(),
        1,
        "unprojected owner frame 3 must not replay"
    );
    assert_eq!(player(&app, target).frame(), 1);
    app.world_mut()
        .gui_mut(target)
        .unwrap()
        .set_animation_frame(2);
    app.update();
    assert_eq!(super::tests::state(&mut app, source).frame(), 1);
    assert_eq!(
        super::tests::state(&mut app, target).frame(),
        2,
        "later direct changes win over acknowledged component writes"
    );
    assert_eq!(
        app.world()
            .get::<GuiAnimationState>(source)
            .unwrap()
            .frame(),
        1
    );
    assert_eq!(
        app.world()
            .get::<GuiAnimationState>(target)
            .unwrap()
            .time_scale(),
        2.
    );
}

#[test]
fn invalid_targets_do_not_consume_pending_playback_and_stale_owners_are_rejected() {
    let (mut app, source, target) = app();
    let source_view = view(&app, source);
    let reference = *app.world().get::<GObjectRef>(source_view).unwrap();
    let fake = app.world_mut().spawn(reference).id();
    app.world_mut()
        .gui_mut(source)
        .unwrap()
        .set_animation_frame(3);
    assert!(!app.world_mut().gui_sync_animation_status(target, fake));
    app.world_mut()
        .get_mut::<FairyGuiRoot>(target)
        .unwrap()
        .object_type = Some(ObjectType::Graph);
    assert!(!app.world_mut().gui_sync_animation_status(target, source));
    assert_eq!(
        player(&app, source).frame(),
        0,
        "failed requests must not drain source controls"
    );
    app.world_mut()
        .get_mut::<FairyGuiRoot>(target)
        .unwrap()
        .object_type = Some(ObjectType::MovieClip);
    assert!(app.world_mut().gui_sync_animation_status(target, source));
    assert_eq!(player(&app, target).frame(), 3);
    app.world_mut().entity_mut(source).remove::<FairyGuiRoot>();
    assert!(!app.world_mut().gui_sync_animation_status(target, source));
    app.update();
    assert!(app.world().get_entity(source_view).is_err());
    assert_eq!(player(&app, target).frame(), 3);
}

#[test]
fn self_sync_keeps_partial_time_and_shorter_timelines_clamp_without_restarting() {
    let (mut app, source, target) = app();
    let source_view = view(&app, source);
    app.world_mut()
        .get_mut::<MovieClipPlayer>(source_view)
        .unwrap()
        .advance(0.0625);
    assert!(
        app.world_mut()
            .gui_sync_animation_status(source_view, source)
    );
    app.world_mut()
        .get_mut::<MovieClipPlayer>(source_view)
        .unwrap()
        .advance(0.0625);
    assert_eq!(
        player(&app, source).frame(),
        1,
        "self sync must preserve fractional frame time"
    );
    app.world_mut()
        .gui_mut(source)
        .unwrap()
        .set_animation_frame(3);
    let target_view = view(&app, target);
    app.world_mut()
        .entity_mut(target_view)
        .insert(MovieClipPlayer::new(&clip(2), 0, false).unwrap());
    assert!(app.world_mut().gui_sync_animation_status(target, source));
    assert_eq!(player(&app, target).frame(), 1);
    app.update();
    assert_eq!(super::tests::state(&mut app, target).frame_count(), 2);
}

#[test]
fn freshly_materialized_loaders_sync_in_initialize_and_reject_obsolete_or_static_content() {
    #[derive(Component)]
    struct NewLoader;
    #[derive(Resource)]
    struct Source(Entity);
    #[derive(Resource, Default)]
    struct Synced(bool);
    let (mut app, source, _, asset) = super::tests::fixture("movie", false);
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::ZERO,
    ));
    app.insert_resource(Source(source))
        .init_resource::<Synced>();
    app.add_systems(
        Update,
        (|roots: Query<Entity, (With<NewLoader>, Added<GuiRootView>)>,
          source: Res<Source>,
          mut synced: ResMut<Synced>,
          mut movies: GuiAnimations| {
            for owner in &roots {
                synced.0 = movies.sync_status(owner, source.0);
            }
        })
        .in_set(GuiSystems::Initialize),
    );
    let url = format!("ui://{}hixt1v", asset.package.id());
    app.world_mut()
        .gui_mut(source)
        .unwrap()
        .set_animation_frame(1);
    let loader = app
        .world_mut()
        .spawn((
            FairyGuiRoot::from_type(ObjectType::Loader),
            GuiIcon::new(&url),
            GuiAnimationState::new(false, 2, 2.),
            NewLoader,
        ))
        .id();
    app.update();
    assert!(app.world().resource::<Synced>().0);
    let current = super::tests::state(&mut app, loader);
    assert_eq!(current.frame(), 1);
    assert!(!current.is_playing());
    assert_eq!(current.time_scale(), 2.);
    super::tests::assert_painted_frame(&app, view(&app, loader));
    app.world_mut().get_mut::<GuiIcon>(loader).unwrap().set("");
    assert!(
        !app.world_mut().gui_sync_animation_status(source, loader),
        "an unprojected owner URL edit invalidates the old timeline"
    );
    app.world_mut()
        .get_mut::<GuiIcon>(loader)
        .unwrap()
        .set(&url);
    let loader_view = view(&app, loader);
    app.world_mut()
        .get_mut::<GuiIcon>(loader_view)
        .unwrap()
        .set("");
    assert!(
        !app.world_mut().gui_sync_animation_status(source, loader),
        "an unprojected view URL edit invalidates the old timeline"
    );
    app.world_mut()
        .get_mut::<GuiIcon>(loader_view)
        .unwrap()
        .set(&url);
    assert!(app.world_mut().gui_sync_animation_status(source, loader));
    app.world_mut().gui_mut(loader).unwrap().set_icon("");
    assert!(
        !app.world_mut().gui_sync_animation_status(source, loader),
        "retained player belongs to the previous URL"
    );
    app.update();
    assert!(!app.world_mut().gui_sync_animation_status(source, loader));
    app.world_mut().gui_mut(loader).unwrap().set_icon(&url);
    app.update();
    assert!(app.world_mut().gui_sync_animation_status(source, loader));
}

#[test]
fn copying_phase_preserves_each_players_ended_state_and_pending_completion() {
    #[derive(Resource, Default)]
    struct Completed(Vec<Entity>);
    for ended_is_source in [true, false] {
        let (mut app, source, target) = app();
        app.init_resource::<Completed>();
        let ended = if ended_is_source { source } else { target };
        let ended_view = view(&app, ended);
        {
            let mut player = app
                .world_mut()
                .get_mut::<MovieClipPlayer>(ended_view)
                .unwrap();
            player.set_play_settings(GuiAnimationPlaySettings {
                start: 1,
                end: 2,
                times: 1,
                end_at: 3,
            });
            player.advance(0.125);
            player.advance(0.125);
            player.advance(0.125);
            assert!(player.is_ended());
        }
        let ended_object = object(&app, ended);
        app.world_mut()
            .non_send_mut::<GuiRuntime>()
            .store_mut()
            .report_animation_frame(ended_object, 3);
        for owner in [source, target] {
            let entity = view(&app, owner);
            app.world_mut().entity_mut(entity).observe(
                |event: On<GuiAnimationComplete>, mut seen: ResMut<Completed>| {
                    seen.0.push(event.entity)
                },
            );
        }
        assert!(app.world_mut().gui_sync_animation_status(target, source));
        assert_eq!(player(&app, target).is_ended(), !ended_is_source);
        app.update();
        app.update();
        assert_eq!(
            app.world().resource::<Completed>().0,
            [ended_view],
            "copy must neither clear nor duplicate completion"
        );
    }
}
