use super::*;
use crate::prelude::*;
use fairygui_core::package::ObjectType;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        crate::FairyGuiPlugin,
    ))
    .init_resource::<ButtonInput<MouseButton>>()
    .add_message::<bevy::input::mouse::MouseWheel>();
    app
}
#[derive(Component)]
struct Business;
#[derive(Resource, Default)]
struct Clicks(usize);

#[test]
fn views_materialize_on_the_original_entity_and_preserve_observers_when_rebuilt() {
    let mut app = app();
    app.init_resource::<Clicks>();
    let entity = app
        .world_mut()
        .spawn((
            Business,
            GuiView::from_type(ObjectType::Text),
            GuiText::new("custom"),
        ))
        .observe(|_: On<GuiClick>, mut clicks: ResMut<Clicks>| clicks.0 += 1)
        .id();
    app.update();
    assert_eq!(app.world().get::<GuiReady>(entity).unwrap().0, entity);
    assert_eq!(
        app.world()
            .non_send::<GuiRuntime>()
            .entity_of(app.world().get::<GObjectRef>(entity).unwrap().0),
        Some(entity)
    );
    let old = app.world().get::<GObjectRef>(entity).unwrap().0;
    app.world_mut()
        .entity_mut(entity)
        .insert(GuiView::from_type(ObjectType::Button));
    assert!(app.world_mut().gui_mut(entity).is_none());
    app.update();
    assert!(app.world().get::<Business>(entity).is_some());
    assert_ne!(app.world().get::<GObjectRef>(entity).unwrap().0, old);
    assert_eq!(
        app.world().get::<GuiText>(entity).unwrap().value(),
        "custom"
    );
    let object = app.world().get::<GObjectRef>(entity).unwrap().0;
    app.world_mut()
        .non_send_mut::<GuiRuntime>()
        .dispatch(fairygui_core::object::EventKind::Click, object);
    app.update();
    assert_eq!(app.world().resource::<Clicks>().0, 1);
}

#[test]
fn removing_a_source_clears_its_projection_without_destroying_the_business_entity() {
    let mut app = app();
    let entity = app
        .world_mut()
        .spawn((
            Business,
            GuiView::from_type(ObjectType::Text),
            GuiText::new("keep"),
        ))
        .id();
    let child = app.world_mut().spawn((Business, ChildOf(entity))).id();
    app.update();
    assert!(app.world().get::<Text>(entity).is_some());
    app.world_mut().entity_mut(entity).remove::<GuiView>();
    app.update();
    assert!(app.world().get::<Business>(entity).is_some());
    assert!(app.world().get::<Business>(child).is_some());
    assert!(app.world().get::<GObjectRef>(entity).is_none());
    assert!(app.world().get::<GuiReady>(entity).is_none());
    assert!(app.world().get::<GuiObjectInfo>(entity).is_none());
    assert!(app.world().get::<Node>(entity).is_none());
    assert!(app.world().get::<Text>(entity).is_none());
    assert_eq!(app.world().get::<GuiText>(entity).unwrap().value(), "keep");
    app.world_mut()
        .entity_mut(entity)
        .insert(GuiView::from_type(ObjectType::Graph));
    app.update();
    assert!(app.world().get::<Business>(entity).is_some());
    assert!(app.world().get::<Text>(entity).is_none());
    assert_eq!(app.world().get::<GuiReady>(entity).unwrap().0, entity);
}

#[test]
fn one_stage_contains_multiple_views_and_tracks_its_selected_window_on_the_first_frame() {
    let mut app = app();
    let window = app
        .world_mut()
        .spawn((
            bevy::window::PrimaryWindow,
            Window {
                resolution: bevy::window::WindowResolution::new(960, 640),
                ..default()
            },
        ))
        .id();
    let root = app
        .world_mut()
        .spawn(FairyGuiRoot::default().with_window(window))
        .id();
    let a = app
        .world_mut()
        .spawn(GuiView::from_type(ObjectType::Component))
        .id();
    let b = app
        .world_mut()
        .spawn(GuiView::from_type(ObjectType::Text).with_parent(root))
        .id();
    app.update();
    assert_eq!(app.world().get::<GuiReady>(root).unwrap().0, root);
    let root_object = app.world().get::<GObjectRef>(root).unwrap().0;
    assert_eq!(
        app.world().non_send::<GuiRuntime>().root_container(),
        Some(root_object)
    );
    assert_eq!(
        app.world().get::<GuiTransform>(root).unwrap().size(),
        Vec2::new(960., 640.)
    );
    for child in [a, b] {
        assert_eq!(app.world().get::<ChildOf>(child).unwrap().parent(), root);
        assert_eq!(
            app.world().get::<GuiObjectInfo>(child).unwrap().parent(),
            Some(root)
        );
    }
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .resolution
        .set(1024., 768.);
    app.update();
    assert_eq!(
        app.world().get::<GuiTransform>(root).unwrap().size(),
        Vec2::new(1024., 768.)
    );
    app.world_mut().despawn(root);
    app.update();
    assert!(app.world().get_entity(a).is_err());
    assert!(app.world().get_entity(b).is_err());
    assert!(
        app.world()
            .non_send::<GuiRuntime>()
            .root_container()
            .is_none()
    );
}

#[test]
fn authored_geometry_and_observers_are_ready_in_the_first_initialize_schedule() {
    #[derive(Resource, Default)]
    struct Seen(bool);
    let mut app = app();
    app.init_resource::<Seen>();
    let entity = app
        .world_mut()
        .spawn((
            Business,
            GuiView::from_type(ObjectType::Text),
            GuiTransform {
                position: Vec2::new(20., 30.),
                size: Vec2::new(200., 40.),
                ..default()
            },
            GuiText::new("first frame"),
        ))
        .id();
    app.add_systems(
        GuiSchedule::Initialize,
        |views: Query<(Entity, &Node, &GuiText, &GuiReady), Added<GuiReady>>,
         mut seen: ResMut<Seen>| {
            for (entity, node, text, ready) in &views {
                assert_eq!(ready.0, entity);
                assert_eq!(node.left, Val::Px(20.));
                assert_eq!(text.value(), "first frame");
                seen.0 = true;
            }
        },
    );
    app.update();
    assert!(app.world().resource::<Seen>().0);
    assert!(app.world().get::<GObjectRef>(entity).is_some());
}

#[test]
fn native_pages_created_after_an_explicit_stage_join_its_render_and_input_order() {
    let mut app = app();
    let stage = app.world_mut().spawn(FairyGuiRoot::default()).id();
    let earlier = app
        .world_mut()
        .spawn(GuiView::from_type(ObjectType::Component))
        .id();
    app.update();
    let package = fairygui_core::FuiPackage::parse(
        "Basics",
        include_bytes!("../../fairygui-core/tests/fixtures/Basics.fui"),
    )
    .unwrap();
    let asset = app
        .world_mut()
        .resource_mut::<Assets<crate::FuiAsset>>()
        .add(crate::FuiAsset {
            package: package.clone(),
            res_key: "ui/Basics".into(),
        });
    let handle = app
        .world_mut()
        .non_send_mut::<GuiRuntime>()
        .create_root(asset, &package, "Demo_Text")
        .unwrap();
    app.update();
    let runtime = app.world().non_send::<GuiRuntime>();
    let object = runtime.root_object(handle).unwrap();
    let stage_object = runtime.root_container().unwrap();
    let page = runtime.entity_of(object).unwrap();
    assert_eq!(
        runtime.store().object(object).unwrap().parent(),
        Some(stage_object)
    );
    assert!(runtime.store().is_on_stage(object));
    assert_eq!(app.world().get::<ChildOf>(page).unwrap().parent(), stage);
    let children: Vec<_> = app.world().get::<Children>(stage).unwrap().iter().collect();
    assert!(
        children.iter().position(|&e| e == earlier).unwrap()
            < children.iter().position(|&e| e == page).unwrap()
    );
}

#[test]
fn empty_views_need_no_asset_and_mount_children_on_the_first_frame() {
    let mut app = app();
    let stage = app.world_mut().spawn(FairyGuiRoot::default()).id();
    let panel = app
        .world_mut()
        .spawn(GuiView::empty().with_size(Vec2::new(320., 200.)))
        .id();
    let child = app
        .world_mut()
        .spawn(GuiView::default().with_parent(panel))
        .id();
    app.update();
    for entity in [panel, child] {
        assert_eq!(app.world().get::<GuiReady>(entity).unwrap().0, entity);
        assert_eq!(
            app.world().get::<GuiObjectInfo>(entity).unwrap().kind(),
            ObjectType::Component
        );
    }
    assert_eq!(app.world().get::<ChildOf>(panel).unwrap().parent(), stage);
    assert_eq!(app.world().get::<ChildOf>(child).unwrap().parent(), panel);
    assert_eq!(
        app.world().get::<GuiTransform>(panel).unwrap().size(),
        Vec2::new(320., 200.)
    );
    assert!(app.world().resource::<Assets<FuiAsset>>().is_empty());
}

fn load_basics(app: &mut App) -> (Handle<FuiAsset>, String) {
    let package = fairygui_core::FuiPackage::parse(
        "Basics",
        include_bytes!("../../fairygui-core/tests/fixtures/Basics.fui"),
    )
    .unwrap();
    let index = package.item_index_by_name("Demo_Text").unwrap();
    let url = format!("ui://{}{}", package.id(), package.item(index).unwrap().id);
    let handle = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .add(FuiAsset {
            package,
            res_key: "ui/Basics".into(),
        });
    (handle, url)
}

#[test]
fn url_views_wait_for_their_package_and_support_name_and_id_urls() {
    let mut app = app();
    let named = app
        .world_mut()
        .spawn((Business, GuiView::from_url("ui://Basics/Demo_Text")))
        .id();
    let missing = app
        .world_mut()
        .spawn(GuiView::from_url("ui://Missing/Demo_Text"))
        .id();
    app.update();
    assert_eq!(
        app.world().get::<GuiMountState>(named),
        Some(&GuiMountState::WaitingForAsset)
    );
    assert!(app.world().get::<GuiReady>(named).is_none());
    let (asset, id_url) = load_basics(&mut app);
    let by_id = app
        .world_mut()
        .spawn(GuiView::from_url(id_url.clone()))
        .id();
    app.update();
    for entity in [named, by_id] {
        assert_eq!(app.world().get::<GuiReady>(entity).unwrap().0, entity);
        let state = app.world().get::<GuiViewState>(entity).unwrap();
        let runtime = app.world().non_send::<GuiRuntime>();
        assert_eq!(
            runtime.roots[state.handle].handle.as_ref().unwrap().id(),
            asset.id()
        );
    }
    assert!(app.world().get::<Business>(named).is_some());
    assert_eq!(app.world().get::<GuiView>(by_id).unwrap().item_name, id_url);
    assert!(app.world().get::<GuiReady>(missing).is_none());
    let old = app.world().get::<GuiViewState>(named).unwrap().object;
    app.world_mut()
        .entity_mut(named)
        .insert(GuiView::from_url("ui://Basics/Demo_Window"));
    app.update();
    assert_ne!(app.world().get::<GuiViewState>(named).unwrap().object, old);
    assert!(app.world().get::<Business>(named).is_some());
    assert_eq!(app.world().get::<GuiReady>(named).unwrap().0, named);
}

#[test]
fn url_views_build_incrementally_and_retain_the_resolved_package() {
    let mut app = app();
    let (asset, _) = load_basics(&mut app);
    let asset_id = asset.id();
    let url = "ui://Basics/Demo_Window";
    let owner = app
        .world_mut()
        .spawn(GuiView::from_url(url).with_build_budget(1))
        .id();
    app.update();
    assert!(app.world().get::<GuiReady>(owner).is_none());
    assert!(app.world().get::<GuiBuildProgress>(owner).is_some());
    drop(asset);
    let mut ready = false;
    for _ in 0..100 {
        app.update();
        if app.world().get::<GuiReady>(owner).is_some() {
            ready = true;
            break;
        }
        assert!(app.world().get::<GuiViewState>(owner).is_none());
    }
    assert!(
        ready,
        "URL view never completed its incremental construction"
    );
    assert!(
        app.world()
            .resource::<Assets<FuiAsset>>()
            .contains(asset_id)
    );
    assert_eq!(app.world().get::<GuiView>(owner).unwrap().item_name, url);
}
