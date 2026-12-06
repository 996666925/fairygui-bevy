use crate::prelude::*;
use bevy::prelude::*;

#[test]
fn property_queries_follow_new_archetypes_rebound_objects_and_entity_generations() {
    use crate::{
        core::package::ObjectType,
        properties::{NativeValue, sync_property},
    };
    #[derive(Component)]
    struct ApplicationChild;
    let mut world = World::new();
    world.init_non_send::<GuiRuntime>();
    let (first, second, image) = {
        let mut runtime = world.non_send_mut::<GuiRuntime>();
        let first = runtime.store_mut().create(ObjectType::Text);
        let second = runtime.store_mut().create(ObjectType::Text);
        let image = runtime.store_mut().create(ObjectType::Image);
        runtime.store_mut().set_object_text(first, "First");
        runtime.store_mut().set_object_text(second, "Second");
        (first, second, image)
    };
    // Warm the cache before any matching archetype exists.
    sync_property::<GuiText>(&mut world);
    let entity = world.spawn(GObjectRef(first)).id();
    sync_property::<GuiText>(&mut world);
    assert_eq!(world.get::<GuiText>(entity).unwrap().value(), "First");
    world.entity_mut(entity).insert(ApplicationChild);
    world.get_mut::<GuiText>(entity).unwrap().set("Edited");
    let later = world.spawn((GObjectRef(second), ApplicationChild)).id();
    sync_property::<GuiText>(&mut world);
    assert_eq!(
        world.non_send::<GuiRuntime>().store().object_text(first),
        Some("Edited")
    );
    assert_eq!(world.get::<GuiText>(later).unwrap().value(), "Second");
    // Rebinding refreshes an unchanged projection from the new object. An old
    // object's last projected value must not turn into a new application edit.
    world.entity_mut(entity).insert(GObjectRef(second));
    sync_property::<GuiText>(&mut world);
    assert_eq!(
        world.non_send::<GuiRuntime>().store().object_text(second),
        Some("Second")
    );
    world.entity_mut(entity).insert(GObjectRef(first));
    world
        .get_mut::<GuiText>(entity)
        .unwrap()
        .set("Explicit rebind edit");
    sync_property::<GuiText>(&mut world);
    assert_eq!(
        world.non_send::<GuiRuntime>().store().object_text(first),
        Some("Explicit rebind edit")
    );
    world.entity_mut(entity).insert(GObjectRef(image));
    sync_property::<GuiText>(&mut world);
    assert!(world.get::<GuiText>(entity).is_none());
    assert!(world.get::<NativeValue<GuiText>>(entity).is_none());
    world.despawn(entity);
    let replacement = world.spawn(GObjectRef(first)).id();
    world
        .non_send_mut::<GuiRuntime>()
        .store_mut()
        .set_object_text(first, "Reused");
    sync_property::<GuiText>(&mut world);
    assert_eq!(world.get::<GuiText>(replacement).unwrap().value(), "Reused");
    assert!(world.get_entity(entity).is_err());
}

#[test]
fn insert_observers_can_edit_or_dispose_later_candidates_in_the_same_pass() {
    use crate::{core::package::ObjectType, properties::sync_property};
    let mut world = World::new();
    world.init_non_send::<GuiRuntime>();
    let objects = {
        let mut runtime = world.non_send_mut::<GuiRuntime>();
        ["Source", "Target", "Disposed"].map(|text| {
            let object = runtime.store_mut().create(ObjectType::Text);
            runtime.store_mut().set_object_text(object, text);
            object
        })
    };
    let [source, target, disposed] = objects.map(|object| world.spawn(GObjectRef(object)).id());
    sync_property::<GuiText>(&mut world);
    world.entity_mut(source).observe(
        move |event: On<Insert<GuiText>>,
              mut texts: Query<&mut GuiText>,
              mut commands: Commands| {
            if event.entity == source {
                texts.get_mut(target).unwrap().set("From observer");
                commands.entity(disposed).despawn();
            }
        },
    );
    world.flush();
    {
        let mut runtime = world.non_send_mut::<GuiRuntime>();
        runtime
            .store_mut()
            .set_object_text(objects[0], "Refresh source");
        runtime
            .store_mut()
            .set_object_text(objects[2], "Refresh disposed");
    }
    sync_property::<GuiText>(&mut world);
    assert_eq!(
        world
            .non_send::<GuiRuntime>()
            .store()
            .object_text(objects[1]),
        Some("From observer")
    );
    assert_eq!(
        world.get::<GuiText>(target).unwrap().value(),
        "From observer"
    );
    assert!(world.get_entity(disposed).is_err());
}

fn fixture(item: &str, loaded: bool) -> (App, Entity, Handle<FuiAsset>) {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        FairyGuiPlugin,
    ))
    .init_resource::<ButtonInput<MouseButton>>()
    .add_message::<bevy::input::mouse::MouseWheel>()
    .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_millis(100),
    ));
    let asset = app.world().resource::<Assets<FuiAsset>>().reserve_handle();
    let owner = app
        .world_mut()
        .spawn(FairyGuiRoot::new(asset.clone(), item))
        .id();
    if loaded {
        load(&mut app, &asset);
        app.update();
    }
    (app, owner, asset)
}
fn load(app: &mut App, handle: &Handle<FuiAsset>) {
    app.world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .insert(
            handle.id(),
            FuiAsset {
                package: crate::core::FuiPackage::parse(
                    "Basics",
                    include_bytes!("../../fairygui-demo/assets/ui/Basics.fui"),
                )
                .unwrap(),
                res_key: "ui/Basics".into(),
            },
        )
        .unwrap();
}

#[test]
fn delayed_owner_properties_are_applied_to_first_render_and_can_be_edited_on_the_view() {
    let (mut app, owner, asset) = fixture("Button1", false);
    assert!(app.world_mut().gui_mut(owner).is_none());
    app.world_mut().entity_mut(owner).insert((
        GuiText::new("Ready"),
        GuiDisplay::hidden(),
        GuiTransform {
            position: Vec2::new(35., 45.),
            size: Vec2::new(160., 40.),
            ..default()
        },
    ));
    for _ in 0..4 {
        app.update();
    }
    assert!(app.world().get::<GuiRootView>(owner).is_none());
    load(&mut app, &asset);
    app.update();
    let view = app.world().get::<GuiRootView>(owner).unwrap().0;
    assert_eq!(app.world().get::<GuiText>(view).unwrap().value(), "Ready");
    assert_eq!(
        app.world().get::<Visibility>(view),
        Some(&Visibility::Hidden)
    );
    let node = app.world().get::<Node>(view).unwrap();
    assert_eq!(
        (node.left, node.top, node.width, node.height),
        (Val::Px(35.), Val::Px(45.), Val::Px(160.), Val::Px(40.))
    );
    app.world_mut()
        .get_mut::<GuiText>(view)
        .unwrap()
        .set("Edited");
    app.world_mut().get_mut::<GuiDisplay>(view).unwrap().visible = true;
    app.update();
    assert_eq!(app.world().get::<GuiText>(owner).unwrap().value(), "Edited");
    assert!(app.world().get::<GuiDisplay>(owner).unwrap().visible());
    let tick = app
        .world()
        .entity(view)
        .get_ref::<GuiText>()
        .unwrap()
        .last_changed();
    app.update();
    assert_eq!(
        app.world()
            .entity(view)
            .get_ref::<GuiText>()
            .unwrap()
            .last_changed(),
        tick
    );
}

#[test]
fn geometry_writes_merge_with_native_changes_and_do_not_replay_during_tweens() {
    let (mut app, owner, _) = fixture("Button1", true);
    let view = app.world().get::<GuiRootView>(owner).unwrap().0;
    app.world_mut()
        .gui_mut(view)
        .unwrap()
        .set_position(Vec2::new(20., 30.));
    app.world_mut()
        .get_mut::<GuiTransform>(view)
        .unwrap()
        .rotation = 45.;
    app.update();
    let transform = app.world().get::<GuiTransform>(view).unwrap();
    assert_eq!(transform.position, Vec2::new(20., 30.));
    assert_eq!(transform.rotation, 45.);
    app.world_mut().gui_mut(owner).unwrap().tween(
        GuiTweenTarget::Position(Vec2::new(120., 30.)),
        1.,
        0,
    );
    app.update();
    let first = app.world().get::<GuiTransform>(view).unwrap().position.x;
    app.world_mut()
        .get_mut::<GuiTransform>(view)
        .unwrap()
        .rotation = 90.;
    app.update();
    let next = app.world().get::<GuiTransform>(view).unwrap();
    assert!(next.position.x > first && next.position.x < 120.);
    assert_eq!(next.rotation, 90.);
}

#[test]
fn transform_component_writes_publish_typed_geometry_events() {
    use fairygui_core::object::EventKind;

    #[derive(Resource, Default)]
    struct Seen(Vec<EventKind>);

    let (mut app, owner, _) = fixture("Button1", true);
    app.init_resource::<Seen>();
    let view = app.world().get::<GuiRootView>(owner).unwrap().0;
    app.world_mut()
        .entity_mut(view)
        .observe(|event: On<GuiXyChanged>, mut seen: ResMut<Seen>| {
            seen.0.push(event.event.kind.clone());
        });
    app.world_mut().entity_mut(view).observe(
        |event: On<GuiSizeChanged>, mut seen: ResMut<Seen>| {
            seen.0.push(event.event.kind.clone());
        },
    );
    {
        let mut transform = app.world_mut().get_mut::<GuiTransform>(view).unwrap();
        transform.position += Vec2::new(13., 17.);
        transform.size += Vec2::new(21., 9.);
    }
    app.update();
    assert_eq!(
        app.world().resource::<Seen>().0,
        vec![EventKind::XyChanged, EventKind::SizeChanged]
    );
}

#[test]
fn scalar_and_full_slider_properties_do_not_undo_each_other() {
    let (mut app, owner, _) = fixture("Slider_HZ", true);
    let view = app.world().get::<GuiRootView>(owner).unwrap().0;
    {
        let mut state = app.world_mut().get_mut::<GuiSliderState>(view).unwrap();
        state.min = -10.;
        state.max = 10.;
        state.value = -2.;
    }
    app.update();
    assert_eq!(app.world().get::<GuiSliderValue>(view).unwrap().0, -2.);
    app.world_mut().get_mut::<GuiSliderValue>(view).unwrap().0 = 3.25;
    app.update();
    assert_eq!(app.world().get::<GuiSliderState>(view).unwrap().value, 3.25);
    app.world_mut().gui_mut(view).unwrap().set_slider_value(7.5);
    app.world_mut()
        .get_mut::<GuiSliderState>(view)
        .unwrap()
        .title_type = 2;
    app.update();
    assert_eq!(app.world().get::<GuiSliderValue>(view).unwrap().0, 7.5);
    assert_eq!(app.world().get::<GuiSliderState>(view).unwrap().value, 7.5);
}

#[test]
fn progress_properties_preserve_native_tween_target_and_display() {
    let (mut app, owner, _) = fixture("ProgressBar", true);
    let view = app.world().get::<GuiRootView>(owner).unwrap().0;
    app.world_mut().get_mut::<GuiProgressValue>(view).unwrap().0 = 0.;
    app.update();
    app.world_mut()
        .gui_mut(view)
        .unwrap()
        .tween_progress(80., 1.);
    app.update();
    let first = app
        .world()
        .get::<GuiProgressState>(view)
        .unwrap()
        .displayed_value();
    app.world_mut()
        .get_mut::<GuiProgressState>(view)
        .unwrap()
        .title_type = 2;
    app.update();
    let state = app.world().get::<GuiProgressState>(view).unwrap();
    assert!(state.is_tweening());
    assert_eq!(state.value, 80.);
    assert!(state.displayed_value() > first && state.displayed_value() < 80.);
}

#[test]
fn observers_can_write_components_in_the_current_frame_and_editors_are_immediate() {
    let (mut app, owner, _) = fixture("Button1", true);
    let view = app.world().get::<GuiRootView>(owner).unwrap().0;
    app.world_mut().entity_mut(view).observe(
        |event: On<GuiClick>, mut texts: Query<&mut GuiText>| {
            texts.get_mut(event.entity).unwrap().set("Clicked");
        },
    );
    let object = app.world().get::<GObjectRef>(view).unwrap().0;
    app.world_mut().trigger(GuiClick::new(view, object));
    app.update();
    assert_eq!(
        app.world()
            .non_send::<GuiRuntime>()
            .store()
            .object_text(object),
        Some("Clicked")
    );
    app.world_mut()
        .gui_mut(owner)
        .unwrap()
        .set_text("Immediate");
    assert_eq!(
        app.world()
            .non_send::<GuiRuntime>()
            .store()
            .object_text(object),
        Some("Immediate")
    );
    app.update();
    assert_eq!(
        app.world().get::<GuiText>(view).unwrap().value(),
        "Immediate"
    );
    app.world_mut().despawn(owner);
    app.update();
    assert!(app.world_mut().gui_mut(view).is_none());
}

fn range_fixture(item: &str) -> (App, Entity) {
    let (mut app, owner, _) = fixture(item, true);
    let view = app.world().get::<GuiRootView>(owner).unwrap().0;
    set_native_range(&mut app, view, 0., 100.);
    if let Some(mut slider) = app.world_mut().get_mut::<GuiSliderValue>(view) {
        slider.0 = 25.;
    } else {
        app.world_mut().get_mut::<GuiProgressValue>(view).unwrap().0 = 25.;
    }
    app.update();
    (app, view)
}
fn set_native_range(app: &mut App, view: Entity, min: f64, max: f64) {
    let slider = app.world().get::<GuiSliderState>(view).is_some();
    let mut object = app.world_mut().gui_mut(view).unwrap();
    if slider {
        object.set_slider_range(min, max);
    } else {
        object.set_progress_range(min, max);
    }
}
fn edit_range(app: &mut App, view: Entity, min: Option<f64>, max: Option<f64>) {
    if let Some(mut state) = app.world_mut().get_mut::<GuiSliderState>(view) {
        if let Some(min) = min {
            state.min = min;
        }
        if let Some(max) = max {
            state.max = max;
        }
    } else {
        let mut state = app.world_mut().get_mut::<GuiProgressState>(view).unwrap();
        if let Some(min) = min {
            state.min = min;
        }
        if let Some(max) = max {
            state.max = max;
        }
    }
}
fn range(app: &App, view: Entity) -> (f64, f64) {
    if let Some(state) = app.world().get::<GuiSliderState>(view) {
        (state.min, state.max)
    } else {
        let state = app.world().get::<GuiProgressState>(view).unwrap();
        (state.min, state.max)
    }
}

#[test]
fn range_bounds_merge_native_edits_per_field_and_validate_the_merged_pair() {
    for item in ["Slider_HZ", "ProgressBar"] {
        for (native, min, max, expected) in [
            ((0., 200.), Some(10.), None, (10., 200.)),
            ((-20., 100.), None, Some(300.), (-20., 300.)),
            ((20., 200.), Some(50.), Some(250.), (50., 250.)),
            // Valid only after taking the untouched maximum from native state.
            ((0., 200.), Some(150.), None, (150., 200.)),
            // A stale snapshot would incorrectly accept this maximum.
            ((80., 100.), None, Some(70.), (80., 100.)),
        ] {
            let (mut app, view) = range_fixture(item);
            set_native_range(&mut app, view, native.0, native.1);
            edit_range(&mut app, view, min, max);
            app.update();
            assert_eq!(
                range(&app, view),
                expected,
                "{item}: native={native:?}, edits={min:?}/{max:?}"
            );
            let property_tick = if item == "Slider_HZ" {
                app.world()
                    .entity(view)
                    .get_ref::<GuiSliderState>()
                    .unwrap()
                    .last_changed()
            } else {
                app.world()
                    .entity(view)
                    .get_ref::<GuiProgressState>()
                    .unwrap()
                    .last_changed()
            };
            app.update();
            assert_eq!(range(&app, view), expected);
            let next_tick = if item == "Slider_HZ" {
                app.world()
                    .entity(view)
                    .get_ref::<GuiSliderState>()
                    .unwrap()
                    .last_changed()
            } else {
                app.world()
                    .entity(view)
                    .get_ref::<GuiProgressState>()
                    .unwrap()
                    .last_changed()
            };
            assert_eq!(next_tick, property_tick);
        }
    }
}

#[test]
fn range_merging_preserves_f64_precision_and_rejects_invalid_pairs_without_losing_value_edits() {
    for item in ["Slider_HZ", "ProgressBar"] {
        let (mut app, view) = range_fixture(item);
        set_native_range(&mut app, view, 0., 16_777_216.875);
        edit_range(&mut app, view, Some(16_777_216.125), None);
        if item == "Slider_HZ" {
            app.world_mut().get_mut::<GuiSliderValue>(view).unwrap().0 = 16_777_216.5;
        } else {
            app.world_mut().get_mut::<GuiProgressValue>(view).unwrap().0 = 16_777_216.5;
        }
        app.update();
        assert_eq!(range(&app, view), (16_777_216.125, 16_777_216.875));
        let value = if item == "Slider_HZ" {
            app.world().get::<GuiSliderValue>(view).unwrap().0
        } else {
            app.world().get::<GuiProgressValue>(view).unwrap().0
        };
        assert_eq!(value, 16_777_216.5);
        for (min, max) in [(f64::NAN, 250.), (10., f64::INFINITY), (210., 200.)] {
            set_native_range(&mut app, view, 10., 200.);
            app.update();
            edit_range(&mut app, view, Some(min), Some(max));
            if let Some(mut state) = app.world_mut().get_mut::<GuiSliderState>(view) {
                state.value = 45.;
                state.title_type = 2;
            } else {
                let mut state = app.world_mut().get_mut::<GuiProgressState>(view).unwrap();
                state.value = 45.;
                state.title_type = 2;
            }
            app.update();
            assert_eq!(range(&app, view), (10., 200.));
            if let Some(state) = app.world().get::<GuiSliderState>(view) {
                assert_eq!((state.value, state.title_type), (45., 2));
            } else {
                let state = app.world().get::<GuiProgressState>(view).unwrap();
                assert_eq!((state.value, state.title_type), (45., 2));
            }
        }
    }
}

#[test]
fn progress_range_merge_keeps_tween_samples_target_and_single_completion() {
    #[derive(Resource, Default)]
    struct Completed(Vec<f64>);
    let (mut app, view) = range_fixture("ProgressBar");
    app.init_resource::<Completed>();
    app.world_mut().entity_mut(view).observe(
        |event: On<GuiProgressTweenComplete>, gui: GuiQuery, mut completed: ResMut<Completed>| {
            let state = gui.progress(event.entity).unwrap();
            assert_eq!((state.min, state.max), (10., 200.));
            assert_eq!(state.displayed_value(), 80.);
            completed.0.push(event.value);
        },
    );
    app.world_mut()
        .gui_mut(view)
        .unwrap()
        .tween_progress(80., 1.);
    app.update();
    let first = app
        .world()
        .get::<GuiProgressState>(view)
        .unwrap()
        .displayed_value();
    set_native_range(&mut app, view, 0., 200.);
    edit_range(&mut app, view, Some(10.), None);
    app.update();
    let state = app.world().get::<GuiProgressState>(view).unwrap();
    assert_eq!((state.min, state.max, state.value), (10., 200., 80.));
    assert!(
        state.is_tweening() && state.displayed_value() > first && state.displayed_value() < 80.
    );
    assert!(app.world().resource::<Completed>().0.is_empty());
    for _ in 0..12 {
        app.update();
    }
    assert_eq!(app.world().resource::<Completed>().0, vec![80.]);
    assert_eq!(range(&app, view), (10., 200.));
}

#[test]
fn initial_text_acknowledgements_follow_rebinding_without_replaying_old_writes() {
    use crate::{
        core::package::ObjectType,
        properties::{InitialNativeValues, NativeValue, sync_property},
    };
    let mut world = World::new();
    world.init_non_send::<GuiRuntime>();
    world.init_resource::<InitialNativeValues<GuiText>>();
    let (first, second) = {
        let mut runtime = world.non_send_mut::<GuiRuntime>();
        let first = runtime.store_mut().create(ObjectType::Text);
        let second = runtime.store_mut().create(ObjectType::Text);
        runtime.store_mut().set_object_text(second, "second object");
        (first, second)
    };
    let entity = world
        .spawn((GObjectRef(first), GuiText::new("first edit")))
        .id();
    world.resource_scope(|world, mut initial: Mut<InitialNativeValues<GuiText>>| {
        initial.apply_pending(
            entity,
            &GuiText::new("first edit"),
            first,
            true,
            &mut world.non_send_mut::<GuiRuntime>(),
        );
    });
    assert_eq!(
        world.non_send::<GuiRuntime>().store().object_text(first),
        Some("first edit")
    );
    assert!(world.get::<NativeValue<GuiText>>(entity).is_none());
    // Rebinding a view retains the same unchanged projection. That text belongs
    // to the previous object and must refresh from its newly bound target.
    world.entity_mut(entity).insert(GObjectRef(second));
    world.resource_scope(|world, mut initial: Mut<InitialNativeValues<GuiText>>| {
        initial.apply_pending(
            entity,
            &GuiText::new("first edit"),
            second,
            true,
            &mut world.non_send_mut::<GuiRuntime>(),
        );
    });
    sync_property::<GuiText>(&mut world);
    assert_eq!(
        world.get::<GuiText>(entity).unwrap().value(),
        "second object"
    );
    assert_eq!(
        world.non_send::<GuiRuntime>().store().object_text(second),
        Some("second object")
    );
    assert!(world.get::<NativeValue<GuiText>>(entity).is_some());
    // Acknowledgements for removed entities cannot attach to later generations.
    let gone = world
        .spawn((GObjectRef(first), GuiText::new("disposed edit")))
        .id();
    world.resource_scope(|world, mut initial: Mut<InitialNativeValues<GuiText>>| {
        initial.apply_pending(
            gone,
            &GuiText::new("disposed edit"),
            first,
            true,
            &mut world.non_send_mut::<GuiRuntime>(),
        );
    });
    world.despawn(gone);
    world
        .non_send_mut::<GuiRuntime>()
        .store_mut()
        .set_object_text(first, "fresh value");
    let replacement = world.spawn(GObjectRef(first)).id();
    sync_property::<GuiText>(&mut world);
    assert_eq!(
        world.get::<GuiText>(replacement).unwrap().value(),
        "fresh value"
    );
}

#[test]
fn owner_property_writes_wait_for_the_current_template_without_editing_the_old_view() {
    use crate::properties::sync_property;
    for window in [false, true] {
        for change in 0..4 {
            let (mut app, root, asset) = fixture("Button1", true);
            let owner = if window {
                app.world_mut().despawn(root);
                let owner = app
                    .world_mut()
                    .spawn(FairyGuiWindow::new(asset, "Button1"))
                    .id();
                app.update();
                owner
            } else {
                root
            };
            let old_view = app.world().get::<GuiRootView>(owner).unwrap().0;
            let old = app.world().get::<GObjectRef>(old_view).unwrap().0;
            let original = app
                .world()
                .non_send::<GuiRuntime>()
                .store()
                .object_text(old)
                .unwrap()
                .to_owned();
            let pending = app.world().resource::<Assets<FuiAsset>>().reserve_handle();
            if window {
                match change {
                    0 => {
                        app.world_mut()
                            .get_mut::<FairyGuiWindow>(owner)
                            .unwrap()
                            .item_name = "Button2".into()
                    }
                    1 => {
                        app.world_mut()
                            .get_mut::<FairyGuiWindow>(owner)
                            .unwrap()
                            .asset = Some(pending.clone())
                    }
                    2 => {
                        app.world_mut().entity_mut(owner).remove::<FairyGuiWindow>();
                    }
                    _ => {
                        let source = app.world().get::<FairyGuiWindow>(owner).unwrap().clone();
                        app.world_mut()
                            .entity_mut(owner)
                            .remove::<FairyGuiWindow>()
                            .insert(source);
                    }
                }
            } else {
                match change {
                    0 => {
                        app.world_mut()
                            .get_mut::<FairyGuiRoot>(owner)
                            .unwrap()
                            .item_name = "Button2".into()
                    }
                    1 => {
                        app.world_mut()
                            .get_mut::<FairyGuiRoot>(owner)
                            .unwrap()
                            .asset = pending.clone()
                    }
                    2 => {
                        app.world_mut().entity_mut(owner).remove::<FairyGuiRoot>();
                    }
                    _ => {
                        let source = app.world().get::<FairyGuiRoot>(owner).unwrap().clone();
                        app.world_mut()
                            .entity_mut(owner)
                            .remove::<FairyGuiRoot>()
                            .insert(source);
                    }
                }
            }
            app.world_mut()
                .entity_mut(owner)
                .insert(GuiText::new("new template text"));
            sync_property::<GuiText>(app.world_mut());
            assert_eq!(
                app.world()
                    .non_send::<GuiRuntime>()
                    .store()
                    .object_text(old),
                Some(original.as_str()),
                "window={window}, change={change}"
            );
            assert_eq!(
                app.world().get::<GuiText>(owner).unwrap().value(),
                "new template text"
            );
            // An explicit old view is still editable until lifecycle disposal.
            app.world_mut()
                .get_mut::<GuiText>(old_view)
                .unwrap()
                .set("explicit old view edit");
            sync_property::<GuiText>(app.world_mut());
            assert_eq!(
                app.world()
                    .non_send::<GuiRuntime>()
                    .store()
                    .object_text(old),
                Some("explicit old view edit")
            );
            assert_eq!(
                app.world().get::<GuiText>(owner).unwrap().value(),
                "new template text"
            );
            app.update();
            assert!(app.world().get_entity(old_view).is_err());
            if change == 1 {
                assert!(app.world().get::<GuiRootView>(owner).is_none());
                load(&mut app, &pending);
                app.update();
            }
            if change != 2 {
                let new_view = app.world().get::<GuiRootView>(owner).unwrap().0;
                assert_ne!(new_view, old_view);
                assert_eq!(
                    app.world().get::<GuiText>(new_view).unwrap().value(),
                    "new template text"
                );
            } else {
                assert!(app.world().get::<GuiRootView>(owner).is_none());
            }
        }
    }
}
