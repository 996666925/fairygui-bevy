//! Compile and exercise build-generated bindings against real materialized ECS.
use bevy::{ecs::system::SystemState, prelude::*};
use fairygui_bevy::{binding::kind, prelude::*};

use crate::ui::{basics, pull_to_refresh};

fn fixture() -> (App, Handle<FuiAsset>) {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        FairyGuiPlugin,
    ))
    .init_resource::<ButtonInput<MouseButton>>()
    .add_message::<bevy::input::mouse::MouseWheel>()
    .register_gui_extension::<basics::DemoWindow>();
    let package =
        fairygui_bevy::core::FuiPackage::parse("Basics", include_bytes!("../assets/ui/Basics.fui"))
            .unwrap();
    let asset = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .add(FuiAsset {
            package,
            res_key: "ui/Basics".into(),
        });
    (app, asset)
}

#[test]
fn generated_binding_resolves_owner_nested_controls_and_auto_extensions_and_rejects_wrong_resources()
 {
    let (mut app, asset) = fixture();
    let owner = app
        .world_mut()
        .spawn(GuiView::new::<basics::DemoWindow>())
        .id();
    let other = app
        .world_mut()
        .spawn(GuiView::from_package(
            asset.clone(),
            basics::Button2::ITEM_NAME,
        ))
        .id();
    let mut query = SystemState::<GuiQuery>::new(app.world_mut());
    assert!(matches!(
        basics::DemoWindow::bind(&query.get(app.world()).unwrap(), owner),
        Err(GuiBindingError::NotReady(_))
    ));
    app.update();
    app.update();
    let gui = query.get(app.world()).unwrap();
    let binding = basics::DemoWindow::bind(&gui, owner).unwrap();
    let view = gui.view(owner).unwrap();
    assert_eq!(binding.root.entity(), view);
    assert_eq!(
        binding.root,
        basics::DemoWindow::bind(&gui, owner).unwrap().root
    );
    let mut handles = std::collections::HashSet::new();
    handles.insert(binding.n0);
    assert!(handles.contains(&binding.n0));
    assert_eq!(binding.n0.entity(), gui.child_by_name(owner, "n0").unwrap());
    assert_eq!(
        app.world()
            .get::<basics::DemoWindow>(view)
            .unwrap()
            .n1
            .entity(),
        binding.n1.entity()
    );
    assert!(
        app.world()
            .get::<GuiExtensionState>(view)
            .unwrap()
            .error()
            .is_none()
    );
    let button = binding.n0.bind(&gui).unwrap();
    assert_eq!(
        gui.get(button.title.entity()).unwrap().kind(),
        fairygui_bevy::core::package::ObjectType::Text
    );
    assert!(matches!(
        GuiHandle::<kind::Text>::new(&gui, binding.n0.entity()),
        Err(GuiBindingError::WrongKind { .. })
    ));
    assert!(matches!(
        basics::Button1::bind(&gui, other),
        Err(GuiBindingError::WrongResource { .. })
    ));
    assert!(matches!(
        GuiHandle::<kind::Button>::child(&gui, view, "missing"),
        Err(GuiBindingError::MissingChild { .. })
    ));

    app.world_mut()
        .get_mut::<GuiText>(button.title.entity())
        .unwrap()
        .set("Typed title");
    app.update();
    assert_eq!(
        query.get(app.world()).unwrap().text(button.title.entity()),
        Some("Typed title")
    );
    app.world_mut()
        .entity_mut(owner)
        .insert(GuiView::new::<basics::Button1>());
    app.update();
    assert!(
        binding
            .root
            .validate(&query.get(app.world()).unwrap())
            .is_err()
    );
    app.world_mut().despawn(owner);
    app.update();
    assert!(
        button
            .title
            .validate(&query.get(app.world()).unwrap())
            .is_err()
    );
}

#[test]
fn generated_controller_pages_edit_ecs_and_transitions_play_without_string_lookups() {
    let (mut app, asset) = fixture();
    let owner = app
        .world_mut()
        .spawn(GuiView::from_package(asset, basics::Button1::ITEM_NAME))
        .id();
    let package = fairygui_bevy::core::FuiPackage::parse(
        "PullToRefresh",
        include_bytes!("../assets/ui/PullToRefresh.fui"),
    )
    .unwrap();
    let asset = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .add(FuiAsset {
            package,
            res_key: "ui/PullToRefresh".into(),
        });
    let header = app
        .world_mut()
        .spawn(GuiView::from_package(
            asset,
            pull_to_refresh::Header::ITEM_NAME,
        ))
        .id();
    app.update();
    app.update();
    let mut query = SystemState::<GuiQuery>::new(app.world_mut());
    let button = basics::Button1::bind(&query.get(app.world()).unwrap(), owner).unwrap();
    assert_eq!(
        button.c_button.selected(&query.get(app.world()).unwrap()),
        Some(basics::Button1ButtonPage::Up)
    );
    let mut controllers = SystemState::<Query<&mut GuiControllers>>::new(app.world_mut());
    assert!(
        button
            .c_button
            .select(
                &mut controllers.get_mut(app.world_mut()).unwrap(),
                basics::Button1ButtonPage::Down
            )
            .unwrap()
    );
    controllers.apply(app.world_mut());
    app.update();
    assert_eq!(
        button.c_button.selected(&query.get(app.world()).unwrap()),
        Some(basics::Button1ButtonPage::Down)
    );
    assert_eq!(
        query
            .get(app.world())
            .unwrap()
            .controller(owner, "button")
            .unwrap()
            .selected_page_id(),
        Some(basics::Button1ButtonPage::Down.id())
    );
    let binding = pull_to_refresh::Header::bind(&query.get(app.world()).unwrap(), header).unwrap();
    let mut edit = SystemState::<GuiMut>::new(app.world_mut());
    assert!(
        binding
            .t_t0
            .play(&mut edit.get_mut(app.world_mut()).unwrap(), 1)
    );
    edit.apply(app.world_mut());
    app.update();
    assert!(
        binding
            .t_t0
            .state(&query.get(app.world()).unwrap())
            .unwrap()
            .is_playing()
    );

    // A controller with the right name but different exported pages must fail
    // before any generated enum can change it.
    #[derive(Debug, Clone, Copy)]
    struct WrongPage;
    impl GuiPage for WrongPage {
        const PAGES: &'static [(&'static str, &'static str)] = &[("wrong", "wrong")];
        fn id(self) -> &'static str {
            "wrong"
        }
        fn from_id(_: &str) -> Option<Self> {
            None
        }
    }
    assert!(matches!(
        GuiController::<WrongPage>::new(&query.get(app.world()).unwrap(), owner, "button"),
        Err(GuiBindingError::ControllerSchema { .. })
    ));
    app.world_mut().despawn(header);
    app.update();
    assert!(
        !binding
            .t_t0
            .play(&mut edit.get_mut(app.world_mut()).unwrap(), 1)
    );
}

#[test]
fn generated_transition_labels_edit_live_playback_and_decode_only_their_events() {
    use crate::ui::transition::{PowerUp, PowerUpT0Label as Label};
    let (mut app, _) = fixture();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_millis(100),
    ));
    let package = fairygui_bevy::core::FuiPackage::parse(
        "Transition",
        include_bytes!("../assets/ui/Transition.fui"),
    )
    .unwrap();
    let asset = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .add(FuiAsset {
            package,
            res_key: "ui/Transition".into(),
        });
    let owner = app
        .world_mut()
        .spawn(GuiView::from_package(asset, PowerUp::ITEM_NAME))
        .id();
    app.update();
    let mut query = SystemState::<GuiQuery>::new(app.world_mut());
    let binding = PowerUp::bind(&query.get(app.world()).unwrap(), owner).unwrap();
    let mut edit = SystemState::<GuiMut>::new(app.world_mut());
    {
        let mut gui = edit.get_mut(app.world_mut()).unwrap();
        let mut transition = binding.t_t0.edit(&mut gui).unwrap();
        assert_eq!(
            transition.set_value(
                Label::PlayNumNow,
                TransitionEditValue::Pair { x: 10., y: 20. }
            ),
            Ok(2)
        );
        transition
            .set_value(Label::End, TransitionEditValue::Pair { x: 60., y: -100. })
            .unwrap();
        transition.set_duration(Label::PlayNumNow, 0.5).unwrap();
        transition
            .set_target(Label::PlayNumNow, Some(binding.value.entity()))
            .unwrap();
        let start_time = transition.label_time(Label::PlayNumNow).unwrap() + 0.25;
        assert!(transition.play(TransitionPlayOptions {
            start_time,
            ..default()
        }));
        assert!(transition.set_paused(true));
    }
    edit.apply(app.world_mut());
    app.update();
    assert_eq!(
        app.world()
            .get::<GuiTransform>(binding.value.entity())
            .unwrap()
            .position(),
        Vec2::new(38., 20.)
    );
    assert!(
        binding
            .t_t0
            .state(&query.get(app.world()).unwrap())
            .unwrap()
            .is_paused()
    );
    {
        let mut gui = edit.get_mut(app.world_mut()).unwrap();
        let mut transition = binding.t_t0.edit(&mut gui).unwrap();
        transition.set_hook(Label::PlayNumNow, Some(42)).unwrap();
        assert!(transition.play(default()));
    }
    edit.apply(app.world_mut());
    let mut hooks = Vec::new();
    let mut callbacks = Vec::new();
    for _ in 0..80 {
        app.update();
        hooks.extend(
            app.world_mut()
                .resource_mut::<Messages<GuiTransitionHook>>()
                .drain(),
        );
        callbacks.extend(
            app.world_mut()
                .resource_mut::<Messages<GuiTransitionCallback>>()
                .drain(),
        );
    }
    assert_eq!(
        callbacks
            .iter()
            .filter(|event| event.callback.listener == 42)
            .count(),
        1
    );
    let start = hooks
        .iter()
        .find(|event| binding.t_t0.label(event) == Some(Label::PlayNumNow) && !event.hook.at_end)
        .unwrap();
    assert!(
        hooks
            .iter()
            .any(|event| binding.t_t0.label(event) == Some(Label::End) && event.hook.at_end)
    );
    assert_eq!(Label::from_name("play_num_now"), Some(Label::PlayNumNow));
    assert_eq!(Label::End.name(), "end");
    let mut wrong = start.clone();
    wrong.entity = Entity::PLACEHOLDER;
    assert_eq!(binding.t_t0.label(&wrong), None);
    wrong = start.clone();
    wrong.hook.transition = "other".into();
    assert_eq!(binding.t_t0.label(&wrong), None);
    wrong = start.clone();
    wrong.hook.label = "missing".into();
    assert_eq!(binding.t_t0.label(&wrong), None);
    app.world_mut().despawn(owner);
    app.update();
    let mut gui = edit.get_mut(app.world_mut()).unwrap();
    assert!(binding.t_t0.edit(&mut gui).is_none());
    assert!(!binding.t_t0.play(&mut gui, 1));
}

#[test]
fn generated_transition_play_checks_live_animation_instead_of_a_stale_ecs_snapshot() {
    let (mut app, _) = fixture();
    let package = fairygui_bevy::core::FuiPackage::parse(
        "PullToRefresh",
        include_bytes!("../assets/ui/PullToRefresh.fui"),
    )
    .unwrap();
    let asset = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .add(FuiAsset {
            package,
            res_key: "ui/PullToRefresh".into(),
        });
    let owner = app
        .world_mut()
        .spawn(GuiView::from_package(
            asset,
            pull_to_refresh::Header::ITEM_NAME,
        ))
        .id();
    app.update();
    let mut query = SystemState::<GuiQuery>::new(app.world_mut());
    let binding = pull_to_refresh::Header::bind(&query.get(app.world()).unwrap(), owner).unwrap();
    let snapshot = app
        .world()
        .get::<GuiTransitions>(binding.root.entity())
        .unwrap()
        .clone();
    let blank = app
        .world_mut()
        .spawn(GuiView::from_type(
            fairygui_bevy::core::package::ObjectType::Component,
        ))
        .id();
    app.update();
    let blank_view = app.world().get::<GuiReady>(blank).unwrap().0;
    // A published snapshot is not authoritative for immediate edits: even if
    // it still advertises t0, the native component must own that transition.
    app.world_mut().entity_mut(blank_view).insert(snapshot);
    let stale = GuiTransition::<pull_to_refresh::HeaderT0Label>::new(
        &query.get(app.world()).unwrap(),
        blank_view,
        binding.t_t0.name(),
    )
    .unwrap();
    assert!(stale.state(&query.get(app.world()).unwrap()).is_some());
    let mut edit = SystemState::<GuiMut>::new(app.world_mut());
    let mut gui = edit.get_mut(app.world_mut()).unwrap();
    assert!(gui.get_mut(blank_view).is_some());
    assert!(stale.edit(&mut gui).is_none());
    assert!(!stale.play(&mut gui, 1));
}

#[test]
fn generated_transition_schemas_reject_wrong_labels_and_stale_matching_snapshots_before_playback() {
    use crate::ui::transition::{GoodHit, PowerUp, PowerUpT0Label};
    let (mut app, _) = fixture();
    let package = fairygui_bevy::core::FuiPackage::parse(
        "Transition",
        include_bytes!("../assets/ui/Transition.fui"),
    )
    .unwrap();
    let asset = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .add(FuiAsset {
            package,
            res_key: "ui/Transition".into(),
        });
    let owner = app
        .world_mut()
        .spawn(GuiView::from_package(asset.clone(), PowerUp::ITEM_NAME))
        .id();
    let other = app
        .world_mut()
        .spawn(GuiView::from_package(asset, GoodHit::ITEM_NAME))
        .id();
    app.update();
    let mut query = SystemState::<GuiQuery>::new(app.world_mut());
    let binding = PowerUp::bind(&query.get(app.world()).unwrap(), owner).unwrap();
    let good_hit = GoodHit::bind(&query.get(app.world()).unwrap(), other).unwrap();
    assert_eq!(
        binding
            .t_t0
            .state(&query.get(app.world()).unwrap())
            .unwrap()
            .label_names(),
        &["end", "play_num_now"]
    );
    assert_eq!(PowerUpT0Label::LABELS, &["play_num_now", "end"]);
    assert!(matches!(
        GuiTransition::<PowerUpT0Label>::new(&query.get(app.world()).unwrap(), other, "t0"),
        Err(GuiBindingError::TransitionSchema { .. })
    ));
    let power_snapshot = app
        .world()
        .get::<GuiTransitions>(binding.root.entity())
        .unwrap()
        .clone();
    let empty_snapshot = app
        .world()
        .get::<GuiTransitions>(good_hit.root.entity())
        .unwrap()
        .clone();
    app.world_mut()
        .entity_mut(binding.root.entity())
        .insert(empty_snapshot);
    assert!(
        binding
            .t_t0
            .state(&query.get(app.world()).unwrap())
            .is_none()
    );
    // The live native schema is valid even when the last projected state is stale.
    let mut edit = SystemState::<GuiMut>::new(app.world_mut());
    assert!(
        binding
            .t_t0
            .edit(&mut edit.get_mut(app.world_mut()).unwrap())
            .is_some()
    );
    // Conversely, a stale matching snapshot cannot authorize a wrong live schema.
    app.world_mut()
        .entity_mut(good_hit.root.entity())
        .insert(power_snapshot);
    let stale = GuiTransition::<PowerUpT0Label>::new(&query.get(app.world()).unwrap(), other, "t0")
        .unwrap();
    let generation = stale
        .state(&query.get(app.world()).unwrap())
        .unwrap()
        .play_generation();
    {
        let mut gui = edit.get_mut(app.world_mut()).unwrap();
        assert!(stale.edit(&mut gui).is_none());
        assert!(!stale.play(&mut gui, 1));
    }
    edit.apply(app.world_mut());
    app.update();
    assert!(stale.state(&query.get(app.world()).unwrap()).is_none());
    let gui = query.get(app.world()).unwrap();
    let actual = good_hit.t_t0.state(&gui).unwrap();
    assert_eq!(actual.play_generation(), generation);
    assert!(!actual.is_playing());
    assert!(actual.label_names().is_empty());
    assert!(
        binding
            .t_t0
            .state(&query.get(app.world()).unwrap())
            .is_some()
    );
}

#[test]
fn typed_views_load_the_generated_package_without_application_handles() {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin {
            file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/assets").into(),
            ..default()
        },
        FairyGuiPlugin,
    ))
    .init_resource::<ButtonInput<MouseButton>>()
    .add_message::<bevy::input::mouse::MouseWheel>()
    .register_gui_extension::<basics::DemoWindow>();
    let first = app
        .world_mut()
        .spawn(GuiView::new::<basics::DemoWindow>())
        .id();
    let second = app
        .world_mut()
        .spawn(GuiView::new::<basics::Button1>().with_build_budget(1))
        .id();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    loop {
        app.update();
        if app.world().get::<GuiReady>(first).is_some()
            && app.world().get::<GuiReady>(second).is_some()
        {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "typed package never loaded"
        );
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(app.world().get::<basics::DemoWindow>(first).is_some());
    let packages = app.world().resource::<Assets<FuiAsset>>();
    assert_eq!(packages.len(), 1);
    let (id, package) = packages.iter().next().unwrap();
    assert_eq!(package.package.id(), basics::PACKAGE_ID);
    assert_eq!(
        app.world()
            .resource::<AssetServer>()
            .get_path(id)
            .unwrap()
            .to_string(),
        basics::PACKAGE_PATH
    );
    app.world_mut().despawn(first);
    for _ in 0..5 {
        app.update();
    }
    assert!(app.world().get::<GuiReady>(second).is_some());
    assert!(app.world().resource::<Assets<FuiAsset>>().contains(id));
}
