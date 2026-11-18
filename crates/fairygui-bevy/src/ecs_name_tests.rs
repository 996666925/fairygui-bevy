use crate::{core::package::FuiPackage, prelude::*, properties::sync_property};
use bevy::{ecs::system::SystemState, prelude::*};

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        FairyGuiPlugin,
    ))
    .init_resource::<ButtonInput<MouseButton>>()
    .add_message::<bevy::input::mouse::MouseWheel>();
    app
}

fn view(app: &App, owner: Entity) -> Entity {
    app.world().get::<GuiRootView>(owner).unwrap().0
}

fn path(app: &mut App, owner: Entity, path: &str) -> Option<Entity> {
    let mut state = SystemState::<GuiQuery>::new(app.world_mut());
    state.get(app.world()).unwrap().child_by_path(owner, path)
}

fn native_name(app: &App, view: Entity) -> &str {
    let object = app.world().get::<GObjectRef>(view).unwrap().0;
    app.world()
        .non_send::<GuiRuntime>()
        .store()
        .object(object)
        .unwrap()
        .name()
}

#[test]
fn names_make_native_nested_controls_discoverable_on_the_first_frame() {
    let mut app = app();
    let panel = app
        .world_mut()
        .spawn((
            FairyGuiRoot::from_type(ObjectType::Component),
            GuiName::new("panel"),
            Name::new("application owner"),
        ))
        .id();
    let button = app
        .world_mut()
        .spawn((
            FairyGuiRoot::from_type(ObjectType::Button).with_parent(panel),
            GuiName::new("确认"),
        ))
        .id();
    let title = app
        .world_mut()
        .spawn((
            FairyGuiRoot::from_type(ObjectType::Text).with_parent(button),
            GuiName::new("title"),
            GuiText::new("确认"),
        ))
        .id();
    app.update();
    let (pv, bv, tv) = (view(&app, panel), view(&app, button), view(&app, title));
    assert_eq!(path(&mut app, panel, "确认/title"), Some(tv));
    let decoration = app
        .world_mut()
        .spawn((Name::new("decoration"), ChildOf(pv)))
        .id();
    let mut state = SystemState::<GuiQuery>::new(app.world_mut());
    let gui = state.get(app.world()).unwrap();
    assert_eq!(gui.name(panel), Some("panel"));
    assert_eq!(gui.name(bv), Some("确认"));
    assert_eq!(gui.child_by_name(panel, "确认"), Some(bv));
    assert_eq!(gui.find_by_name(panel, "title"), Some(tv));
    assert_eq!(gui.name(decoration), None);
    assert_eq!(gui.child_by_name(panel, "decoration"), None);
    assert_eq!(app.world().get::<Name>(pv).unwrap().as_str(), "panel");
    assert_eq!(
        app.world().get::<Name>(panel).unwrap().as_str(),
        "application owner"
    );
    assert_eq!(
        app.world().get::<Name>(decoration).unwrap().as_str(),
        "decoration"
    );
    assert!(app.world().resource::<Assets<FuiAsset>>().is_empty());
}

#[test]
fn renaming_from_owner_view_and_native_code_updates_paths_without_replaying_old_names() {
    let mut app = app();
    let panel = app
        .world_mut()
        .spawn(FairyGuiRoot::from_type(ObjectType::Component))
        .id();
    let child = app
        .world_mut()
        .spawn((
            FairyGuiRoot::from_type(ObjectType::Graph).with_parent(panel),
            GuiName::new("before"),
        ))
        .id();
    app.update();
    let entity = view(&app, child);
    let object = app.world().get::<GObjectRef>(entity).unwrap().0;
    app.world_mut()
        .get_mut::<GuiName>(child)
        .unwrap()
        .set("from owner");
    app.update();
    assert_eq!(path(&mut app, panel, "before"), None);
    assert_eq!(path(&mut app, panel, "from owner"), Some(entity));

    app.world_mut()
        .get_mut::<GuiName>(entity)
        .unwrap()
        .set("from view");
    app.update();
    assert_eq!(path(&mut app, panel, "from owner"), None);
    assert_eq!(path(&mut app, panel, "from view"), Some(entity));
    assert_eq!(
        app.world().get::<GuiName>(child).unwrap().value(),
        "from view"
    );
    app.world_mut()
        .non_send_mut::<GuiRuntime>()
        .store_mut()
        .set_name(object, "native");
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(native_name(&app, entity), "native");
    assert_eq!(app.world().get::<GuiName>(child).unwrap().value(), "native");
    assert_eq!(app.world().get::<Name>(entity).unwrap().as_str(), "native");
    assert_eq!(path(&mut app, panel, "native"), Some(entity));
    assert_eq!(view(&app, child), entity);

    app.world_mut().get_mut::<GuiName>(child).unwrap().set("");
    app.update();
    assert_eq!(native_name(&app, entity), "");
    assert_eq!(app.world().get::<Name>(entity).unwrap().as_str(), "Graph");
    let mut state = SystemState::<GuiQuery>::new(app.world_mut());
    assert_eq!(
        state.get(app.world()).unwrap().child_by_name(panel, ""),
        Some(entity)
    );

    // Projection does not make unchanged names look edited every frame.
    let name_tick = app
        .world()
        .entity(entity)
        .get_ref::<GuiName>()
        .unwrap()
        .last_changed();
    let debug_tick = app
        .world()
        .entity(entity)
        .get_ref::<Name>()
        .unwrap()
        .last_changed();
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(
        app.world()
            .entity(entity)
            .get_ref::<GuiName>()
            .unwrap()
            .last_changed(),
        name_tick
    );
    assert_eq!(
        app.world()
            .entity(entity)
            .get_ref::<Name>()
            .unwrap()
            .last_changed(),
        debug_tick
    );
}

#[test]
fn removed_name_components_keep_native_names_and_bevy_names_do_not_rename_controls() {
    let mut app = app();
    let owner = app
        .world_mut()
        .spawn((
            FairyGuiRoot::from_type(ObjectType::Graph),
            GuiName::new("retained"),
        ))
        .id();
    app.update();
    let entity = view(&app, owner);
    app.world_mut().entity_mut(owner).remove::<GuiName>();
    app.world_mut()
        .entity_mut(entity)
        .remove::<GuiName>()
        .insert(Name::new("debug only"));
    app.update();
    assert_eq!(native_name(&app, entity), "retained");
    assert!(app.world().get::<GuiName>(owner).is_none());
    assert_eq!(
        app.world().get::<GuiName>(entity).unwrap().value(),
        "retained"
    );
    assert_eq!(
        app.world().get::<Name>(entity).unwrap().as_str(),
        "retained"
    );
}

#[test]
fn pending_package_and_window_names_survive_loading_hiding_and_source_replacement() {
    let mut app = app();
    let asset = app.world().resource::<Assets<FuiAsset>>().reserve_handle();
    let root = app
        .world_mut()
        .spawn((
            FairyGuiRoot::new(asset.clone(), "Button1"),
            GuiName::new("package root"),
        ))
        .id();
    let window = app
        .world_mut()
        .spawn((
            FairyGuiWindow::new(asset.clone(), "WindowA"),
            GuiName::new("inventory"),
        ))
        .id();
    app.update();
    assert!(app.world().get::<GuiRootView>(root).is_none());
    assert!(app.world().get::<GuiRootView>(window).is_none());
    let package = FuiPackage::parse(
        "Basics",
        include_bytes!("../../fairygui-core/tests/fixtures/Basics.fui"),
    )
    .unwrap();
    app.world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .insert(
            asset.id(),
            FuiAsset {
                package,
                res_key: "ui/Basics".into(),
            },
        )
        .unwrap();
    app.update();
    let (rv, wv) = (view(&app, root), view(&app, window));
    assert_eq!(native_name(&app, rv), "package root");
    assert_eq!(native_name(&app, wv), "inventory");
    let identity = app
        .world()
        .get::<GuiObjectInfo>(rv)
        .unwrap()
        .package_item_id()
        .map(str::to_owned);
    assert!(identity.is_some());
    app.world_mut()
        .get_mut::<GuiName>(rv)
        .unwrap()
        .set("renamed resource instance");
    app.world_mut()
        .get_mut::<FairyGuiWindow>(window)
        .unwrap()
        .visible = false;
    app.update();
    assert_eq!(
        app.world()
            .get::<GuiObjectInfo>(rv)
            .unwrap()
            .package_item_id(),
        identity.as_deref()
    );
    app.world_mut()
        .get_mut::<GuiName>(window)
        .unwrap()
        .set("hidden inventory");
    app.world_mut()
        .get_mut::<FairyGuiWindow>(window)
        .unwrap()
        .visible = true;
    app.update();
    assert_eq!(view(&app, window), wv);
    assert_eq!(native_name(&app, wv), "hidden inventory");

    app.world_mut()
        .entity_mut(root)
        .insert(FairyGuiRoot::from_type(ObjectType::Graph));
    app.world_mut()
        .get_mut::<GuiName>(root)
        .unwrap()
        .set("replacement");
    sync_property::<GuiName>(app.world_mut());
    assert_eq!(
        native_name(&app, rv),
        "renamed resource instance",
        "an invalidated owner must not edit the old view"
    );
    app.update();
    assert!(app.world().get_entity(rv).is_err());
    assert_eq!(native_name(&app, view(&app, root)), "replacement");
    assert!(
        app.world()
            .get::<GuiObjectInfo>(view(&app, root))
            .unwrap()
            .package_item_id()
            .is_none()
    );
    app.world_mut().entity_mut(window).despawn();
    app.update();
    assert!(app.world().get_entity(wv).is_err());
}

#[test]
fn initialize_and_post_layout_name_edits_are_visible_before_the_same_frame_finishes() {
    #[derive(Component)]
    struct Rename;
    let mut app = app();
    app.add_systems(
        Update,
        (|mut names: Query<&mut GuiName, (With<Rename>, Added<GuiRootView>)>| {
            for mut name in &mut names {
                name.set("initialized");
            }
        })
        .in_set(GuiSystems::Initialize),
    );
    app.add_systems(
        Update,
        (|gui: GuiQuery, mut names: Query<(&GuiRootView, &mut GuiName), With<Rename>>| {
            for (view, mut name) in &mut names {
                assert_eq!(gui.name(view.0), Some("initialized"));
                name.set("post layout");
            }
        })
        .in_set(GuiSystems::PostLayout),
    );
    let owner = app
        .world_mut()
        .spawn((
            FairyGuiRoot::from_type(ObjectType::Graph),
            GuiName::new("initial"),
            Rename,
        ))
        .id();
    app.update();
    let entity = view(&app, owner);
    assert_eq!(native_name(&app, entity), "post layout");
    assert_eq!(
        app.world().get::<GuiObjectInfo>(entity).unwrap().name(),
        "post layout"
    );
    assert_eq!(
        app.world().get::<Name>(entity).unwrap().as_str(),
        "post layout"
    );
}
