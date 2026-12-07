use crate::core::{object::EventKind, widget::ControlData};
use crate::prelude::*;
use bevy::{ecs::system::SystemState, prelude::*};

const BASE_ICON: &str = "ui://9leh0eyfrpmb6";
const SELECTED_ICON: &str = "ui://9leh0eyfrpmbh";

#[test]
fn exported_button_instance_styles_and_selection_are_projected_on_the_first_frame() {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        FairyGuiPlugin,
    ))
    .init_resource::<ButtonInput<MouseButton>>()
    .add_message::<bevy::input::mouse::MouseWheel>();
    let asset = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .add(FuiAsset {
            package: crate::core::FuiPackage::parse(
                "ButtonInstance",
                include_bytes!("../../fairygui-core/tests/fixtures/ButtonInstance.fui"),
            )
            .unwrap(),
            res_key: "ui/ButtonInstance".into(),
        });
    let owner = app
        .world_mut()
        .spawn(GuiView::from_package(asset, "Main"))
        .id();
    app.update();
    for (name, value, selected, size, color) in [
        ("common", "COMMON", false, 24., Color::srgb_u8(51, 153, 204)),
        ("check", "CHECK ON", true, 26., Color::srgb_u8(204, 102, 51)),
        (
            "nested",
            "NESTED ON",
            true,
            28.,
            Color::srgb_u8(102, 204, 153),
        ),
        (
            "bound",
            "BOUND BASE",
            false,
            22.,
            Color::srgb_u8(204, 153, 51),
        ),
    ] {
        let button = child(&mut app, owner, name);
        let mut title = child(&mut app, button, "title");
        if name == "nested" {
            title = child(&mut app, title, "title");
        }
        assert_eq!(
            app.world().get::<GuiText>(title).unwrap().value(),
            value,
            "{name}"
        );
        assert_eq!(
            app.world().get::<GuiButtonSelected>(button).unwrap().0,
            selected,
            "{name}"
        );
        assert_eq!(
            app.world().get::<GuiTextFormat>(title).unwrap().font_size as f32,
            size,
            "{name}"
        );
        assert_eq!(
            app.world().get::<GuiColor>(title).unwrap().0,
            color,
            "{name}"
        );
        assert_eq!(
            app.world().get::<TextFont>(title).unwrap().font_size,
            bevy::text::FontSize::Px(size),
            "{name}"
        );
    }
    let nested = child(&mut app, owner, "nested");
    let label = child(&mut app, nested, "title");
    let title = child(&mut app, label, "title");
    app.world_mut()
        .get_mut::<GuiText>(nested)
        .unwrap()
        .set("Runtime nested");
    app.world_mut()
        .get_mut::<GuiTextFormat>(nested)
        .unwrap()
        .font_size = 32;
    app.update();
    assert_eq!(
        app.world().get::<GuiText>(title).unwrap().value(),
        "NESTED ON"
    );
    app.world_mut()
        .get_mut::<GuiButtonSelected>(nested)
        .unwrap()
        .0 = false;
    for _ in 0..3 {
        app.update();
        assert_eq!(child(&mut app, nested, "title"), label);
        assert_eq!(child(&mut app, label, "title"), title);
        assert_eq!(
            app.world().get::<GuiText>(title).unwrap().value(),
            "Runtime nested"
        );
        assert_eq!(
            app.world().get::<GuiTextFormat>(title).unwrap().font_size,
            32
        );
        assert_eq!(
            app.world().get::<TextFont>(title).unwrap().font_size,
            bevy::text::FontSize::Px(32.)
        );
    }
}

fn fixture(loaded: bool) -> (App, Entity, Handle<FuiAsset>) {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        FairyGuiPlugin,
    ))
    .init_resource::<ButtonInput<MouseButton>>()
    .add_message::<bevy::input::mouse::MouseWheel>();
    let asset = app.world().resource::<Assets<FuiAsset>>().reserve_handle();
    let owner = app
        .world_mut()
        .spawn(GuiView::from_package(asset.clone(), "Button2"))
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
fn child(app: &mut App, owner: Entity, name: &str) -> Entity {
    SystemState::<GuiQuery>::new(app.world_mut())
        .get(app.world())
        .unwrap()
        .child_by_name(owner, name)
        .unwrap()
}
fn view(app: &App, owner: Entity) -> Entity {
    app.world().get::<GuiReady>(owner).unwrap().0
}

#[test]
fn ecs_related_controller_and_page_apply_before_selection_and_retain_identity_after_move() {
    use crate::core::package::ObjectType;
    use crate::properties::sync_property;
    let mut world = World::new();
    world.init_non_send::<GuiRuntime>();
    let (parents, button, pages) = {
        let package = crate::core::FuiPackage::parse(
            "Bag",
            include_bytes!("../../fairygui-demo/assets/ui/Bag.fui"),
        )
        .unwrap();
        let mut runtime = world.non_send_mut::<GuiRuntime>();
        let first = runtime
            .create_root(Handle::default(), &package, "BagWin")
            .unwrap();
        let second = runtime
            .create_root(Handle::default(), &package, "BagWin")
            .unwrap();
        let parents = [
            runtime.root_object(first).unwrap(),
            runtime.root_object(second).unwrap(),
        ];
        let pages = runtime
            .store()
            .object(parents[0])
            .unwrap()
            .control()
            .component()
            .unwrap()
            .controller("page")
            .unwrap()
            .page_ids
            .clone();
        let button = runtime.store_mut().create(ObjectType::Button);
        runtime.store_mut().set_parent(button, Some(parents[0]));
        (parents, button, pages)
    };
    let entity = world.spawn(GObjectRef(button)).id();
    sync_property::<GuiButtonSettings>(&mut world);
    sync_property::<GuiButtonSelected>(&mut world);
    {
        let mut settings = world.get_mut::<GuiButtonSettings>(entity).unwrap();
        settings.mode = ButtonMode::Check;
        settings.related_controller = Some("page".into());
        settings.related_page_id = Some(pages[2].clone());
    }
    world.get_mut::<GuiButtonSelected>(entity).unwrap().0 = true;
    crate::properties::sync(&mut world);
    let index = |world: &World, owner| {
        world
            .non_send::<GuiRuntime>()
            .store()
            .object(owner)
            .unwrap()
            .control()
            .component()
            .unwrap()
            .controller("page")
            .unwrap()
            .selected_index
    };
    assert_eq!(index(&world, parents[0]), 2);
    assert!(world.get::<GuiButtonSelected>(entity).unwrap().0);
    world
        .non_send_mut::<GuiRuntime>()
        .store_mut()
        .set_parent(button, Some(parents[1]));
    world
        .get_mut::<GuiButtonSettings>(entity)
        .unwrap()
        .sound_volume_scale = 0.5;
    world.get_mut::<GuiButtonSelected>(entity).unwrap().0 = false;
    crate::properties::sync(&mut world);
    assert_eq!(index(&world, parents[0]), 0);
    assert_eq!(index(&world, parents[1]), 0);
    world
        .non_send_mut::<GuiRuntime>()
        .store_mut()
        .set_controller_page_index(parents[1], "page", 2);
    crate::properties::sync(&mut world);
    assert!(
        !world.get::<GuiButtonSelected>(entity).unwrap().0,
        "unrelated same-name controller must not select the moved button"
    );
    world
        .non_send_mut::<GuiRuntime>()
        .store_mut()
        .remove(parents[0]);
    crate::properties::sync(&mut world);
    assert_eq!(
        world
            .get::<GuiButtonSettings>(entity)
            .unwrap()
            .related_controller,
        None
    );
    {
        let mut settings = world.get_mut::<GuiButtonSettings>(entity).unwrap();
        settings.related_controller = Some("page".into());
        settings.related_page_id = Some(pages[1].clone());
    }
    world.get_mut::<GuiButtonSelected>(entity).unwrap().0 = true;
    crate::properties::sync(&mut world);
    assert_eq!(index(&world, parents[1]), 1);
    // Native controller replacement clears its page even if the button stays
    // selected, and changing settings alone must not emit user change events.
    world
        .get_mut::<GuiButtonSettings>(entity)
        .unwrap()
        .related_controller = None;
    crate::properties::sync(&mut world);
    assert_eq!(
        world
            .get::<GuiButtonSettings>(entity)
            .unwrap()
            .related_page_id,
        None
    );
    assert!(world.get::<GuiButtonSelected>(entity).unwrap().0);
    assert_eq!(index(&world, parents[1]), 1);
    let tick = world
        .entity(entity)
        .get_ref::<GuiButtonSettings>()
        .unwrap()
        .last_changed();
    crate::properties::sync(&mut world);
    assert_eq!(
        world
            .entity(entity)
            .get_ref::<GuiButtonSettings>()
            .unwrap()
            .last_changed(),
        tick
    );
    assert!(
        world
            .non_send_mut::<GuiRuntime>()
            .drain_events()
            .all(|event| event.kind != EventKind::StateChanged)
    );
}

#[test]
fn delayed_owner_settings_select_before_initialize_and_keep_base_title_and_icon() {
    #[derive(Resource, Default)]
    struct Seen(bool);
    fn inspect(roots: Query<Entity, Added<GuiReady>>, gui: GuiQuery, mut seen: ResMut<Seen>) {
        for owner in &roots {
            assert_eq!(gui.button_settings(owner).unwrap().mode, ButtonMode::Check);
            assert_eq!(gui.text(owner), Some("Base"));
            assert_eq!(
                gui.text(gui.child_by_name(owner, "title").unwrap()),
                Some("Selected")
            );
            assert_eq!(
                gui.icon(gui.child_by_name(owner, "icon").unwrap()),
                Some(SELECTED_ICON)
            );
            seen.0 = true;
        }
    }
    let (mut app, owner, asset) = fixture(false);
    app.init_resource::<Seen>()
        .add_systems(crate::GuiSchedule::Initialize, inspect);
    app.world_mut().entity_mut(owner).insert((
        GuiButtonSettings {
            mode: ButtonMode::Check,
            selected_title: Some("Selected".into()),
            selected_icon: Some(SELECTED_ICON.into()),
            ..default()
        },
        GuiButtonSelected(true),
        GuiText::new("Base"),
        GuiIcon(BASE_ICON.into()),
    ));
    app.update();
    assert!(!app.world().resource::<Seen>().0);
    load(&mut app, &asset);
    app.update();
    assert!(app.world().resource::<Seen>().0);
    let button = view(&app, owner);
    let title = child(&mut app, owner, "title");
    let icon = child(&mut app, owner, "icon");
    assert!(app.world().get::<GuiButtonSelected>(button).unwrap().0);
    assert_eq!(
        app.world().get::<GuiIcon>(button).unwrap().value(),
        BASE_ICON
    );
    app.world_mut()
        .get_mut::<GuiButtonSettings>(button)
        .unwrap()
        .selected_title = Some("Updated".into());
    app.world_mut()
        .get_mut::<GuiButtonSettings>(button)
        .unwrap()
        .selected_icon = None;
    app.update();
    assert_eq!(
        app.world().get::<GuiText>(title).unwrap().value(),
        "Updated"
    );
    assert_eq!(app.world().get::<GuiText>(button).unwrap().value(), "Base");
    assert_eq!(app.world().get::<GuiIcon>(icon).unwrap().value(), BASE_ICON);
    app.world_mut()
        .get_mut::<GuiIcon>(button)
        .unwrap()
        .0
        .clear();
    app.world_mut()
        .get_mut::<GuiButtonSettings>(button)
        .unwrap()
        .selected_icon = Some(SELECTED_ICON.into());
    app.update();
    app.world_mut()
        .get_mut::<GuiButtonSettings>(button)
        .unwrap()
        .selected_icon = None;
    app.update();
    assert_eq!(app.world().get::<GuiIcon>(icon).unwrap().value(), "");
}

#[test]
fn current_frame_settings_control_internal_clicks_and_mode_reset_does_not_emit_state_changed() {
    #[derive(Resource, Default)]
    struct Request(Option<Entity>);
    #[derive(Resource, Default)]
    struct Changes(usize);
    fn click(mut request: ResMut<Request>, mut gui: GuiMut) {
        if let Some(entity) = request.0.take() {
            assert!(gui.get_mut(entity).unwrap().fire_click(false));
        }
    }
    let (mut app, owner, _) = fixture(true);
    app.init_resource::<Request>()
        .init_resource::<Changes>()
        .add_systems(
            crate::GuiInputSchedule,
            click
                .after(crate::GuiSystems::Input)
                .before(crate::GuiSystems::Publish),
        );
    let button = view(&app, owner);
    app.world_mut().entity_mut(button).observe(
        |_event: On<GuiStateChanged>, mut changes: ResMut<Changes>| {
            changes.0 += 1;
        },
    );
    {
        let mut settings = app
            .world_mut()
            .get_mut::<GuiButtonSettings>(button)
            .unwrap();
        settings.mode = ButtonMode::Check;
        settings.change_state_on_click = false;
    }
    app.world_mut().resource_mut::<Request>().0 = Some(button);
    app.update();
    assert!(!app.world().get::<GuiButtonSelected>(button).unwrap().0);
    app.world_mut()
        .get_mut::<GuiButtonSettings>(button)
        .unwrap()
        .change_state_on_click = true;
    app.world_mut().resource_mut::<Request>().0 = Some(button);
    app.update();
    assert!(app.world().get::<GuiButtonSelected>(button).unwrap().0);
    assert_eq!(app.world().resource::<Changes>().0, 1);
    app.world_mut()
        .get_mut::<GuiButtonSettings>(button)
        .unwrap()
        .mode = ButtonMode::Common;
    app.update();
    assert!(!app.world().get::<GuiButtonSelected>(button).unwrap().0);
    assert_eq!(app.world().resource::<Changes>().0, 1);
    app.world_mut()
        .get_mut::<GuiButtonSettings>(button)
        .unwrap()
        .mode = ButtonMode::Radio;
    app.world_mut()
        .get_mut::<GuiButtonSelected>(button)
        .unwrap()
        .0 = true;
    app.update();
    app.world_mut().resource_mut::<Request>().0 = Some(button);
    app.update();
    assert!(app.world().get::<GuiButtonSelected>(button).unwrap().0);
    assert_eq!(app.world().resource::<Changes>().0, 1);
}

#[test]
fn direct_fire_click_updates_selection_once_without_click_or_popup_and_retains_feedback() {
    use crate::core::widget::ButtonState;
    #[derive(Resource, Default)]
    struct Seen {
        changed: Vec<bool>,
        clicks: usize,
    }
    let (mut app, owner, asset) = fixture(true);
    let button = view(&app, owner);
    let mut source = GuiView::from_package(asset, "Component12");
    source.active = false;
    let popup = app.world_mut().spawn(source).id();
    app.world_mut()
        .entity_mut(button)
        .insert(GuiButtonPopup(Some(popup)))
        .observe(
            |event: On<GuiStateChanged>,
             selected: Query<&GuiButtonSelected>,
             mut seen: ResMut<Seen>| {
                seen.changed.push(selected.get(event.entity).unwrap().0);
            },
        )
        .observe(|_: On<GuiClick>, mut seen: ResMut<Seen>| {
            seen.clicks += 1;
        });
    app.init_resource::<Seen>();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::ZERO,
    ));
    app.update();
    app.world_mut()
        .gui_mut(owner)
        .unwrap()
        .set_button_settings(GuiButtonSettings {
            mode: ButtonMode::Check,
            sound: None,
            ..default()
        });
    assert!(app.world_mut().gui_mut(owner).unwrap().fire_click(true));
    app.update();
    assert_eq!(app.world().resource::<Seen>().changed, [true]);
    assert_eq!(app.world().resource::<Seen>().clicks, 0);
    assert!(app.world().resource::<GuiPopupState>().stack().is_empty());
    assert!(app.world_mut().gui_mut(button).unwrap().fire_click(false));
    app.update();
    assert_eq!(app.world().resource::<Seen>().changed, [true, false]);
    app.world_mut()
        .gui_mut(owner)
        .unwrap()
        .set_button_settings(GuiButtonSettings {
            mode: ButtonMode::Common,
            down_effect: 2,
            down_effect_value: 0.8,
            ..default()
        });
    app.world_mut().gui_mut(owner).unwrap().set_visible(false);
    app.world_mut().gui_mut(owner).unwrap().set_touchable(false);
    assert!(app.world_mut().gui_mut(owner).unwrap().fire_click(true));
    let object = app.world().get::<GObjectRef>(button).unwrap().0;
    let state = |app: &App| {
        let runtime = app.world().non_send::<GuiRuntime>();
        let object = runtime.store().object(object).unwrap();
        let ControlData::Button(data) = object.control() else {
            panic!()
        };
        assert!(!data.pressed);
        (data.interaction_state, object.scale_x(), object.scale_y())
    };
    assert_eq!(state(&app).0, ButtonState::Over);
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_millis(100),
    ));
    app.update();
    assert_eq!(state(&app), (ButtonState::Down, 0.8, 0.8));
    app.update();
    assert_eq!(state(&app), (ButtonState::Up, 1., 1.));
    assert_eq!(app.world().resource::<Seen>().changed, [true, false]);
    assert_eq!(app.world().resource::<Seen>().clicks, 0);
    assert!(app.world().resource::<GuiPopupState>().stack().is_empty());
    assert_eq!(view(&app, owner), button);
    assert!(!app.world_mut().gui_mut(popup).unwrap().fire_click(true));
}

#[test]
fn effect_edits_restore_held_scale_and_invalid_values_do_not_block_other_settings() {
    let (mut app, owner, _) = fixture(true);
    let button = view(&app, owner);
    let object = app.world().get::<GObjectRef>(button).unwrap().0;
    app.world_mut()
        .get_mut::<GuiTransform>(button)
        .unwrap()
        .scale = Vec2::new(2., 3.);
    app.world_mut()
        .get_mut::<GuiButtonSettings>(button)
        .unwrap()
        .down_effect = 2;
    app.update();
    app.world_mut()
        .non_send_mut::<GuiRuntime>()
        .store_mut()
        .set_button_pressed(object, true);
    app.update();
    assert!(
        app.world()
            .get::<GuiTransform>(button)
            .unwrap()
            .scale
            .abs_diff_eq(Vec2::new(1.6, 2.4), 0.001)
    );
    app.world_mut()
        .get_mut::<GuiButtonSettings>(button)
        .unwrap()
        .down_effect_value = 0.5;
    app.update();
    assert!(
        app.world()
            .get::<GuiTransform>(button)
            .unwrap()
            .scale
            .abs_diff_eq(Vec2::new(1., 1.5), 0.001)
    );
    {
        let mut settings = app
            .world_mut()
            .get_mut::<GuiButtonSettings>(button)
            .unwrap();
        settings.down_effect = 99;
        settings.down_effect_value = f32::NAN;
        settings.sound_volume_scale = f32::INFINITY;
        settings.change_state_on_click = false;
        settings.selected_title = Some("Still updated".into());
    }
    app.update();
    let settings = app.world().get::<GuiButtonSettings>(button).unwrap();
    assert_eq!((settings.down_effect, settings.down_effect_value), (2, 0.5));
    assert_eq!(settings.sound_volume_scale, 1.);
    assert!(!settings.change_state_on_click);
    assert_eq!(settings.selected_title.as_deref(), Some("Still updated"));
    app.world_mut()
        .non_send_mut::<GuiRuntime>()
        .store_mut()
        .set_button_pressed(object, false);
    app.update();
    assert!(
        app.world()
            .get::<GuiTransform>(button)
            .unwrap()
            .scale
            .abs_diff_eq(Vec2::new(2., 3.), 0.001)
    );
}

#[test]
fn direct_edits_merge_with_components_and_retained_views_dispose_with_the_owner() {
    let (mut app, owner, _) = fixture(true);
    let button = view(&app, owner);
    let object = app.world().get::<GObjectRef>(button).unwrap().0;
    app.world_mut()
        .non_send_mut::<GuiRuntime>()
        .store_mut()
        .set_button_sound_volume(object, 0.35);
    app.world_mut()
        .get_mut::<GuiButtonSettings>(button)
        .unwrap()
        .selected_title = Some("Merged".into());
    app.update();
    let settings = app
        .world()
        .get::<GuiButtonSettings>(button)
        .unwrap()
        .clone();
    assert_eq!(settings.sound_volume_scale, 0.35);
    let configured = GuiButtonSettings {
        mode: ButtonMode::Check,
        change_state_on_click: false,
        selected_title: Some("Direct".into()),
        sound: Some("click.wav".into()),
        ..settings
    };
    app.world_mut()
        .gui_mut(owner)
        .unwrap()
        .set_button_settings(configured.clone());
    let ControlData::Button(data) = app
        .world()
        .non_send::<GuiRuntime>()
        .store()
        .object(object)
        .unwrap()
        .control()
    else {
        panic!()
    };
    assert_eq!(data.mode, ButtonMode::Check);
    app.update();
    assert_eq!(
        app.world().get::<GuiButtonSettings>(button),
        Some(&configured)
    );
    {
        let mut runtime = app.world_mut().non_send_mut::<GuiRuntime>();
        assert!(!runtime.store_mut().click_button(object));
        assert_eq!(
            runtime.store_mut().take_queued_sounds(),
            vec![(object, "click.wav".into(), 0.35)]
        );
    }
    let tick = app
        .world()
        .entity(button)
        .get_ref::<GuiButtonSettings>()
        .unwrap()
        .last_changed();
    app.update();
    assert_eq!(
        app.world()
            .entity(button)
            .get_ref::<GuiButtonSettings>()
            .unwrap()
            .last_changed(),
        tick
    );
    let child = app
        .world_mut()
        .spawn((Node::default(), ChildOf(button)))
        .id();
    app.world_mut()
        .get_mut::<GuiButtonSettings>(button)
        .unwrap()
        .mode = ButtonMode::Common;
    app.update();
    assert!(app.world().get_entity(child).is_ok());
    app.world_mut().despawn(owner);
    app.update();
    assert!(app.world().get_entity(button).is_err());
    assert!(app.world().get_entity(child).is_err());
}
