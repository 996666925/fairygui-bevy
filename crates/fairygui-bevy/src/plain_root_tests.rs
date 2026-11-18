use super::*;
use crate::prelude::*;
use bevy::ecs::system::RunSystemOnce;
use fairygui_core::package::ObjectType;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin {
            file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures").into(),
            ..default()
        },
        FairyGuiPlugin,
    ))
    .init_resource::<ButtonInput<MouseButton>>()
    .add_message::<bevy::input::mouse::MouseWheel>()
    .register_asset_loader(bevy::image::ImageLoader::new(
        bevy::image::CompressedImageFormats::NONE,
    ));
    app
}
fn view(app: &App, owner: Entity) -> Entity {
    app.world().get::<GuiRootView>(owner).unwrap().0
}
fn object(app: &App, owner: Entity) -> GObjectId {
    app.world().get::<GuiRootInstance>(owner).unwrap().object
}

#[test]
fn plain_controls_publish_first_frame_properties_without_loading_or_registering_packages() {
    let mut app = app();
    let movie = app
        .world_mut()
        .spawn(FairyGuiRoot::from_type(ObjectType::MovieClip))
        .id();
    let text = app
        .world_mut()
        .spawn((
            FairyGuiRoot::from_type(ObjectType::Text)
                .with_position(Vec2::new(12., 24.))
                .with_size(Vec2::new(200., 40.)),
            GuiText::new("Hello ECS"),
        ))
        .id();
    let graph = app
        .world_mut()
        .spawn((
            FairyGuiRoot::from_type(ObjectType::Graph).with_size(Vec2::new(100., 80.)),
            GuiGraph {
                kind: GraphType::Rect,
                fill_color: Color::srgb(1., 0., 0.),
                ..default()
            },
        ))
        .id();
    let input = app
        .world_mut()
        .spawn((
            FairyGuiRoot::from_type(ObjectType::InputText).with_size(Vec2::new(200., 40.)),
            GuiText::new(""),
            GuiTextInputSettings {
                prompt_text: Some("Type here".into()),
                ..default()
            },
        ))
        .id();
    app.update();
    let movie_state = app
        .world()
        .get::<GuiAnimationState>(view(&app, movie))
        .unwrap();
    assert!(movie_state.is_playing());
    assert_eq!(movie_state.frame(), 0);
    assert_eq!(movie_state.time_scale(), 1.);
    let text_view = view(&app, text);
    assert_eq!(app.world().get::<Text>(text_view).unwrap().0, "Hello ECS");
    assert_eq!(
        app.world().get::<Node>(text_view).unwrap().left,
        Val::Px(12.)
    );
    assert!(
        app.world()
            .get::<bevy::text::EditableText>(view(&app, input))
            .is_some()
    );
    assert!(
        app.world()
            .get::<input_prompt::InputPromptView>(view(&app, input))
            .is_some()
    );
    assert!(app.world().get::<GuiGraph>(view(&app, graph)).is_some());
    let gui = app.world().non_send::<GuiRuntime>();
    assert_eq!(gui.registry.len(), 0);
    assert!(gui.asset_handle_for(object(&app, text)).is_none());
    assert_eq!(
        gui.store
            .object(object(&app, text))
            .unwrap()
            .source_package_id(),
        None
    );
    let field = gui.store.object_text_field(object(&app, text)).unwrap();
    assert_eq!(
        (field.font_size, field.leading, field.auto_size),
        (12, 2, 1)
    );
    assert_eq!(
        field.color,
        fairygui_core::color::Color::from_rgba8(0, 0, 0, 255)
    );
    assert!(app.world().resource::<Assets<FuiAsset>>().is_empty());
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(view(&app, text), text_view);
    app.world_mut()
        .get_mut::<GuiText>(text)
        .unwrap()
        .set("Changed");
    app.update();
    assert_eq!(app.world().get::<Text>(text_view).unwrap().0, "Changed");
}

#[test]
fn native_list_and_tree_defaults_are_projected_before_the_first_view_layout() {
    let mut app = app();
    let list = app
        .world_mut()
        .spawn(FairyGuiRoot::from_type(ObjectType::List).with_size(Vec2::new(240., 160.)))
        .id();
    let rows: Vec<_> = [50., 80.]
        .into_iter()
        .map(|width| {
            app.world_mut()
                .spawn(
                    FairyGuiRoot::from_type(ObjectType::Component)
                        .with_parent(list)
                        .with_size(Vec2::new(width, 20.)),
                )
                .id()
        })
        .collect();
    let tree = app
        .world_mut()
        .spawn(FairyGuiRoot::from_type(ObjectType::Tree))
        .id();
    app.update();
    assert!(
        app.world()
            .get::<GuiListLayout>(view(&app, list))
            .unwrap()
            .auto_resize_item
    );
    assert!(app.world().get::<GuiOpaque>(view(&app, list)).unwrap().0);
    assert!(app.world().get::<GuiOpaque>(view(&app, tree)).unwrap().0);
    assert_eq!(
        app.world()
            .get::<GuiTreeSettings>(view(&app, tree))
            .unwrap()
            .indent,
        15
    );
    for &row in &rows {
        assert_eq!(
            app.world().get::<Node>(view(&app, row)).unwrap().width,
            Val::Px(240.)
        );
    }
    let list_view = view(&app, list);
    app.world_mut()
        .get_mut::<GuiListLayout>(list_view)
        .unwrap()
        .auto_resize_item = false;
    let first = view(&app, rows[0]);
    app.world_mut()
        .get_mut::<GuiTransform>(first)
        .unwrap()
        .size
        .x = 60.;
    app.update();
    assert_eq!(app.world().get::<Node>(first).unwrap().width, Val::Px(60.));
    assert_eq!(view(&app, rows[0]), first);
}

#[test]
fn plain_loader_movies_play_by_default_and_explicit_pause_still_wins() {
    let mut app = app();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_millis(100),
    ));
    let package = FuiPackage::parse(
        "Bag",
        include_bytes!("../../fairygui-core/tests/fixtures/Bag.fui"),
    )
    .unwrap();
    let asset = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .add(FuiAsset {
            package,
            res_key: "ui/Bag".into(),
        });
    let active = app
        .world_mut()
        .spawn((
            FairyGuiRoot::from_type(ObjectType::Loader),
            GuiIcon::new("ui://Bag/quan"),
        ))
        .id();
    let paused = app
        .world_mut()
        .spawn((
            FairyGuiRoot::from_type(ObjectType::Loader),
            GuiIcon::new("ui://Bag/quan"),
            GuiAnimationState::new(false, 2, 1.),
        ))
        .id();
    app.update();
    let (active_view, paused_view) = (view(&app, active), view(&app, paused));
    let state = *app.world().get::<GuiAnimationState>(active_view).unwrap();
    assert!(state.playing);
    assert!(state.frame_count() > 2);
    let start = state.frame;
    let mut advanced = false;
    for _ in 0..8 {
        app.update();
        advanced |= app
            .world()
            .get::<GuiAnimationState>(active_view)
            .unwrap()
            .frame
            != start;
        let paused = app.world().get::<GuiAnimationState>(paused_view).unwrap();
        assert!(!paused.playing);
        assert_eq!(paused.frame, 2);
    }
    assert!(advanced);
    assert!(app.world().resource::<Assets<FuiAsset>>().contains(&asset));
}

#[test]
fn plain_rich_text_loads_images_rebuilds_owned_content_and_accepts_bitmap_fonts_by_url() {
    let mut app = app();
    let owner = app
        .world_mut()
        .spawn((
            FairyGuiRoot::from_type(ObjectType::RichText).with_size(Vec2::new(200., 60.)),
            GuiText::new("<b>Before</b><img src='inline-animation.png' width='16' height='8'>"),
        ))
        .id();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        app.update();
        let entity = view(&app, owner);
        let ready = app
            .world()
            .get::<InlineImageParts>(entity)
            .unwrap()
            .iter()
            .any(|part| {
                app.world()
                    .get::<rich_text::InlineImagePending>(part)
                    .is_none()
            });
        if ready {
            break;
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let entity = view(&app, owner);
    let part = app
        .world()
        .get::<InlineImageParts>(entity)
        .unwrap()
        .iter()
        .next()
        .unwrap();
    let application = app
        .world_mut()
        .spawn((Node::default(), ChildOf(entity)))
        .id();
    app.world_mut()
        .get_mut::<GuiText>(owner)
        .unwrap()
        .set("<i>After</i>");
    app.update();
    assert!(app.world().get_entity(part).is_err());
    assert!(app.world().get_entity(application).is_ok());
    assert_eq!(view(&app, owner), entity);
    let package = FuiPackage::parse(
        "BitmapText",
        include_bytes!("../../fairygui-core/tests/fixtures/BitmapText.fui"),
    )
    .unwrap();
    let _asset = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .add(FuiAsset {
            package,
            res_key: "fonts/BitmapText".into(),
        });
    app.world_mut()
        .get_mut::<GuiTextFormat>(entity)
        .unwrap()
        .font = Some("ui://BitmapText/HitNumber".into());
    app.world_mut()
        .get_mut::<GuiText>(owner)
        .unwrap()
        .set("123");
    app.update();
    assert!(app.world().get::<BitmapGlyphs>(entity).is_some());
    assert!(
        !app.world()
            .get::<BitmapGlyphs>(entity)
            .unwrap()
            .0
            .is_empty()
    );
    assert!(
        app.world()
            .non_send::<GuiRuntime>()
            .asset_handle_for(object(&app, owner))
            .is_none()
    );
    app.world_mut().entity_mut(owner).despawn();
    app.update();
    assert!(app.world().get_entity(entity).is_err());
    assert!(app.world().get_entity(application).is_err());
}

#[test]
fn native_loader_uses_external_images_and_retains_its_root_entity_on_url_changes() {
    let mut app = app();
    let owner = app
        .world_mut()
        .spawn((
            FairyGuiRoot::from_type(ObjectType::Loader).with_size(Vec2::new(80., 40.)),
            GuiIcon::new("inline-animation.png"),
            GuiLoaderSettings {
                auto_size: true,
                ..default()
            },
        ))
        .id();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        app.update();
        if app.world().get::<GuiLoaderState>(view(&app, owner)) == Some(&GuiLoaderState::Ready) {
            break;
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let entity = view(&app, owner);
    assert_eq!(
        app.world().get::<GuiTransform>(entity).unwrap().size(),
        Vec2::new(8., 4.)
    );
    let visual = app
        .world()
        .get::<MovieSource>(entity)
        .unwrap()
        .visual
        .unwrap();
    app.world_mut().get_mut::<GuiIcon>(owner).unwrap().set("");
    app.update();
    assert!(app.world().get_entity(visual).is_err());
    assert_eq!(view(&app, owner), entity);
    assert_eq!(
        app.world().get::<GuiLoaderState>(entity),
        Some(&GuiLoaderState::Empty)
    );
}

#[test]
fn nested_plain_roots_mount_reparent_hide_and_dispose_using_existing_owner_aliases() {
    let mut app = app();
    let parent = app
        .world_mut()
        .spawn(FairyGuiRoot::from_type(ObjectType::Component))
        .id();
    let other = app
        .world_mut()
        .spawn(FairyGuiRoot::from_type(ObjectType::Component))
        .id();
    let child = app
        .world_mut()
        .spawn((
            FairyGuiRoot::from_type(ObjectType::Text).with_parent(parent),
            GuiText::new("nested"),
        ))
        .id();
    for _ in 0..3 {
        app.update();
    }
    let entity = view(&app, child);
    let id = object(&app, child);
    assert_eq!(
        app.world()
            .non_send::<GuiRuntime>()
            .store
            .object(id)
            .unwrap()
            .parent(),
        Some(object(&app, parent))
    );
    app.world_mut().gui_mut(child).unwrap().set_text("direct");
    app.update();
    assert_eq!(app.world().get::<Text>(entity).unwrap().0, "direct");
    app.world_mut()
        .get_mut::<FairyGuiRoot>(child)
        .unwrap()
        .parent = Some(other);
    app.world_mut().entity_mut(parent).despawn();
    app.update();
    assert_eq!(view(&app, child), entity);
    assert_eq!(
        app.world()
            .non_send::<GuiRuntime>()
            .store
            .object(id)
            .unwrap()
            .parent(),
        Some(object(&app, other))
    );
    app.world_mut()
        .get_mut::<FairyGuiRoot>(child)
        .unwrap()
        .active = false;
    app.update();
    assert!(!app.world().non_send::<GuiRuntime>().store.is_on_stage(id));
    app.world_mut()
        .get_mut::<FairyGuiRoot>(child)
        .unwrap()
        .active = true;
    app.update();
    assert!(app.world().non_send::<GuiRuntime>().store.is_on_stage(id));
    app.world_mut().entity_mut(child).remove::<FairyGuiRoot>();
    assert!(app.world_mut().gui_mut(child).is_none());
    app.update();
    assert!(app.world().get_entity(entity).is_err());
    assert!(!app.world().non_send::<GuiRuntime>().store.contains(id));
}

#[test]
fn replacing_package_and_plain_sources_invalidates_stale_aliases_and_preserves_owner_properties() {
    let mut app = app();
    let package = FuiPackage::parse(
        "Basics",
        include_bytes!("../../fairygui-core/tests/fixtures/Basics.fui"),
    )
    .unwrap();
    let asset = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .add(FuiAsset {
            package,
            res_key: "ui/Basics".into(),
        });
    let owner = app
        .world_mut()
        .spawn((
            FairyGuiRoot::new(asset.clone(), "Button1"),
            GuiText::new("Owner"),
        ))
        .id();
    app.update();
    let old = view(&app, owner);
    app.world_mut()
        .entity_mut(owner)
        .insert(FairyGuiRoot::from_type(ObjectType::Text));
    assert!(app.world_mut().gui_mut(owner).is_none());
    app.update();
    assert!(app.world().get_entity(old).is_err());
    let plain = view(&app, owner);
    assert_eq!(app.world().get::<Text>(plain).unwrap().0, "Owner");
    app.world_mut()
        .entity_mut(owner)
        .insert(FairyGuiRoot::new(asset, "Button1"));
    assert!(app.world_mut().gui_mut(owner).is_none());
    app.update();
    assert!(app.world().get_entity(plain).is_err());
    assert_eq!(
        app.world()
            .get::<GuiText>(view(&app, owner))
            .unwrap()
            .value(),
        "Owner"
    );
}

#[test]
fn typed_events_use_plain_view_entities_and_follow_the_native_parent_chain() {
    #[derive(Resource, Default)]
    struct Seen(Vec<Entity>);
    let mut app = app();
    app.init_resource::<Seen>();
    let parent = app
        .world_mut()
        .spawn(FairyGuiRoot::from_type(ObjectType::Component))
        .id();
    let child = app
        .world_mut()
        .spawn(FairyGuiRoot::from_type(ObjectType::Graph).with_parent(parent))
        .id();
    for _ in 0..3 {
        app.update();
    }
    let (pv, cv) = (view(&app, parent), view(&app, child));
    for entity in [pv, cv] {
        app.world_mut().entity_mut(entity).observe(
            |event: On<GuiClick>, mut seen: ResMut<Seen>| {
                seen.0.push(event.entity);
            },
        );
    }
    let id = object(&app, child);
    app.world_mut()
        .non_send_mut::<GuiRuntime>()
        .dispatch(fairygui_core::object::EventKind::Click, id);
    app.world_mut().run_system_once(emit_gui_events).unwrap();
    assert_eq!(app.world().resource::<Seen>().0, vec![cv, pv]);
}

#[test]
fn native_roots_follow_window_size_and_kind_changes_invalidate_owner_aliases_immediately() {
    let mut app = app();
    let window = app
        .world_mut()
        .spawn((
            Window {
                resolution: bevy::window::WindowResolution::new(1600, 1200)
                    .with_scale_factor_override(2.),
                ..default()
            },
            bevy::window::PrimaryWindow,
        ))
        .id();
    let owner = app
        .world_mut()
        .spawn(FairyGuiRoot::from_type(ObjectType::Component).with_window_size())
        .id();
    app.update();
    let entity = view(&app, owner);
    assert_eq!(
        app.world().get::<Node>(entity).unwrap().width,
        Val::Px(800.)
    );
    assert_eq!(
        app.world().get::<Node>(entity).unwrap().height,
        Val::Px(600.)
    );
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .resolution
        .set_physical_resolution(2000, 1400);
    app.update();
    assert_eq!(view(&app, owner), entity);
    assert_eq!(
        app.world().get::<Node>(entity).unwrap().width,
        Val::Px(1000.)
    );
    app.world_mut()
        .get_mut::<FairyGuiRoot>(owner)
        .unwrap()
        .object_type = Some(ObjectType::Graph);
    assert!(app.world_mut().gui_mut(owner).is_none());
    app.update();
    assert!(app.world().get_entity(entity).is_err());
    assert_eq!(
        app.world()
            .get::<GuiObjectInfo>(view(&app, owner))
            .unwrap()
            .kind(),
        ObjectType::Graph
    );
    let replacement = view(&app, owner);
    app.world_mut().entity_mut(owner).remove::<FairyGuiRoot>();
    app.world_mut()
        .entity_mut(owner)
        .insert(FairyGuiRoot::from_type(ObjectType::Graph));
    assert!(app.world_mut().gui_mut(owner).is_none());
    app.update();
    assert!(app.world().get_entity(replacement).is_err());
}

#[test]
fn native_nested_first_views_and_parent_cycles_use_the_existing_mount_states() {
    let mut app = app();
    let parent = app
        .world_mut()
        .spawn(FairyGuiRoot::from_type(ObjectType::Component))
        .id();
    let child = app
        .world_mut()
        .spawn(FairyGuiRoot::from_type(ObjectType::Component).with_parent(parent))
        .id();
    let leaf = app
        .world_mut()
        .spawn((
            FairyGuiRoot::from_type(ObjectType::Text).with_parent(child),
            GuiText::new("first frame"),
        ))
        .id();
    app.update();
    let entity = view(&app, leaf);
    assert_eq!(app.world().get::<Text>(entity).unwrap().0, "first frame");
    assert_eq!(
        app.world().get::<ChildOf>(entity).unwrap().parent(),
        view(&app, child)
    );
    app.world_mut()
        .get_mut::<FairyGuiRoot>(parent)
        .unwrap()
        .parent = Some(child);
    app.update();
    assert_eq!(
        app.world().get::<GuiRootMountState>(parent),
        Some(&GuiRootMountState::ParentCycle)
    );
    assert_eq!(
        app.world().get::<GuiRootMountState>(child),
        Some(&GuiRootMountState::ParentCycle)
    );
    assert!(
        !app.world()
            .non_send::<GuiRuntime>()
            .store
            .is_on_stage(object(&app, leaf))
    );
    app.world_mut()
        .get_mut::<FairyGuiRoot>(parent)
        .unwrap()
        .parent = None;
    app.update();
    assert_eq!(view(&app, leaf), entity);
    assert!(
        app.world()
            .non_send::<GuiRuntime>()
            .store
            .is_on_stage(object(&app, leaf))
    );
}

#[test]
fn plain_children_do_not_borrow_an_exported_parents_local_font_namespace() {
    let mut app = app();
    let package = FuiPackage::parse(
        "BitmapText",
        include_bytes!("../../fairygui-core/tests/fixtures/BitmapText.fui"),
    )
    .unwrap();
    let asset = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .add(FuiAsset {
            package,
            res_key: "fonts/BitmapText".into(),
        });
    let parent = app
        .world_mut()
        .spawn(FairyGuiRoot::new(asset, "Demo_Text"))
        .id();
    let child = app
        .world_mut()
        .spawn((
            FairyGuiRoot::from_type(ObjectType::Text).with_parent(parent),
            GuiText::new("123"),
            GuiTextFormat {
                font: Some("HitNumber".into()),
                ..default()
            },
        ))
        .id();
    for _ in 0..3 {
        app.update();
    }
    let entity = view(&app, child);
    assert!(
        app.world()
            .non_send::<GuiRuntime>()
            .asset_handle_for(object(&app, child))
            .is_none()
    );
    assert!(app.world().get::<BitmapGlyphs>(entity).is_none());
    assert_eq!(app.world().get::<Text>(entity).unwrap().0, "123");
    app.world_mut()
        .get_mut::<GuiTextFormat>(child)
        .unwrap()
        .font = Some("ui://BitmapText/HitNumber".into());
    app.update();
    assert!(app.world().get::<BitmapGlyphs>(entity).is_some());
}
