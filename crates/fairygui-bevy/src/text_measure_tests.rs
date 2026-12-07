use super::*;
use crate::prelude::*;
use bevy::ecs::system::SystemState;

fn fixture() -> (App, Entity, Entity, Handle<Font>) {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        FairyGuiPlugin,
    ))
    .init_resource::<Assets<Font>>()
    .init_resource::<ButtonInput<MouseButton>>()
    .add_message::<bevy::input::mouse::MouseWheel>();
    let font = app.world().resource::<Assets<Font>>().reserve_handle();
    app.insert_resource(GuiFont(Some(font.clone())));
    let asset = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .add(FuiAsset {
            package: FuiPackage::parse(
                "Chat",
                include_bytes!("../../fairygui-demo/assets/ui/Chat.fui"),
            )
            .unwrap(),
            res_key: "ui/Chat".into(),
        });
    let owner = app.world_mut().spawn(FairyGuiRoot::new(asset, "Main")).id();
    app.update();
    let mut state = SystemState::<GuiQuery>::new(app.world_mut());
    let list = state
        .get(app.world())
        .unwrap()
        .child_by_name(owner, "list")
        .unwrap();
    (app, owner, list, font)
}
fn load_font(app: &mut App, handle: &Handle<Font>) {
    let font = Font::from_bytes(
        include_bytes!("../../fairygui-demo/assets/fonts/NotoSansSC-VF.ttf").to_vec(),
    );
    app.world_mut()
        .resource_mut::<Assets<Font>>()
        .insert(handle.id(), font)
        .unwrap();
}

#[test]
fn inline_atlas_measurement_reflows_when_page_dependencies_arrive_and_disappear() {
    use crate::atlas::LayaAtlas;
    let (mut app, _, _, _) = fixture();
    let source = "icons/measure.atlas";
    let handle: Handle<LayaAtlas> = app.world().resource::<AssetServer>().load(source);
    let page = app.world().resource::<Assets<Image>>().reserve_handle();
    let dimensions = fairygui_core::text::ImageDimensions {
        width: Some(40),
        height: None,
    };
    let measured = |app: &App| {
        let assets = app.world().resource::<Assets<FuiAsset>>();
        let own = assets.iter().next().unwrap().1;
        app.world()
            .non_send::<GuiRuntime>()
            .text_measurer
            .borrow()
            .image_size(Some(own), source, dimensions)
            .unwrap()
    };
    assert_eq!(measured(&app), Vec2::new(40., 0.));
    let (data, _) =
        crate::atlas::parse(include_bytes!("../tests/fixtures/inline-animation.atlas")).unwrap();
    app.world_mut()
        .resource_mut::<Assets<LayaAtlas>>()
        .insert(
            handle.id(),
            LayaAtlas {
                pages: vec![page.clone()],
                data: std::sync::Arc::new(data),
            },
        )
        .unwrap();
    app.update();
    assert_eq!(measured(&app), Vec2::new(40., 0.));
    app.world_mut()
        .resource_mut::<Assets<Image>>()
        .insert(page.id(), Image::default())
        .unwrap();
    app.update();
    assert_eq!(measured(&app), Vec2::new(40., 8.));
    assert!(
        app.world()
            .resource::<AssetServer>()
            .get_handle::<Image>(source)
            .is_none()
    );
    app.world_mut()
        .resource_mut::<Assets<Image>>()
        .remove(page.id());
    app.update();
    assert_eq!(measured(&app), Vec2::new(40., 0.));
}
fn config() -> GuiVirtualList {
    GuiVirtualList::new(60, |index, row| {
        row.set_icon("ui://Chat/r1");
        if let Some(mut msg) = row.child_by_path("msg") {
            let text = if index % 2 == 0 {
                "Hello".into()
            } else {
                "Long message with CJK 中文 and wrapping. ".repeat(9)
            };
            msg.set_text(&text);
        }
    })
    .with_item_provider(|index| {
        Some(
            if index % 2 == 0 {
                "chatLeft"
            } else {
                "chatRight"
            }
            .into(),
        )
    })
}

#[test]
fn synchronous_row_measurement_updates_bubbles_and_virtual_geometry_before_post_layout() {
    let (mut app, owner, list, font) = fixture();
    load_font(&mut app, &font);
    app.world_mut().entity_mut(list).insert(config());
    app.update();
    let mut queries = SystemState::<GuiQuery>::new(app.world_mut());
    let gui = queries.get(app.world()).unwrap();
    let rows = gui.list(list).unwrap().items().to_vec();
    assert!(!rows.is_empty());
    let mut ids = Vec::new();
    for &row in &rows {
        let index = app.world().get::<GuiListRow>(row).unwrap().index();
        let msg = gui.child_by_name(row, "msg").unwrap();
        let size = gui.transform(msg).unwrap().size();
        let bubble = gui
            .child_by_name(row, if index % 2 == 0 { "n0" } else { "n9" })
            .unwrap();
        let bubble_size = gui.transform(bubble).unwrap().size();
        assert!(
            size.x > 10. && size.x <= 663.,
            "measured text size {size:?}"
        );
        assert!((bubble_size.x - size.x - 37.).abs() < 0.1);
        assert!((bubble_size.y - size.y - 27.).abs() < 0.1);
        if index % 2 == 1 {
            assert!(
                size.y > 80.,
                "long messages must wrap before native row layout"
            );
            assert!(gui.transform(row).unwrap().size().y > 100.);
            assert!((gui.transform(msg).unwrap().position().x + size.x - 785.).abs() < 0.1);
            assert!(
                (gui.transform(bubble).unwrap().position().x + bubble_size.x - 811.).abs() < 0.1
            );
        }
        ids.push(app.world().get::<GObjectRef>(msg).unwrap().0);
    }
    let sizes: Vec<_> = rows
        .iter()
        .map(|&row| gui.transform(row).unwrap().size())
        .collect();
    app.update();
    let mut queries = SystemState::<GuiQuery>::new(app.world_mut());
    let gui = queries.get(app.world()).unwrap();
    assert_eq!(gui.list(list).unwrap().items(), rows);
    assert_eq!(
        rows.iter()
            .map(|&row| gui.transform(row).unwrap().size())
            .collect::<Vec<_>>(),
        sizes
    );
    app.world_mut().entity_mut(owner).despawn();
    app.update();
    app.update();
    let service = app.world().non_send::<GuiRuntime>().text_measurer.borrow();
    assert!(
        ids.iter()
            .all(|id| !service.requested.contains(id) && !service.cache.contains_key(id))
    );
}

#[test]
fn pending_font_retries_and_ecs_text_edits_do_not_use_stale_physical_node_sizes() {
    let (mut app, owner, list, font) = fixture();
    app.world_mut().entity_mut(list).insert(config());
    app.update();
    let row = app.world().get::<GuiListState>(list).unwrap().items()[0];
    let mut state = SystemState::<GuiQuery>::new(app.world_mut());
    let msg = state
        .get(app.world())
        .unwrap()
        .child_by_name(row, "msg")
        .unwrap();
    load_font(&mut app, &font);
    app.update();
    let mut state = SystemState::<GuiQuery>::new(app.world_mut());
    let before = state
        .get(app.world())
        .unwrap()
        .transform(msg)
        .unwrap()
        .size();
    assert!(before.x > 10.);
    let asset = app
        .world()
        .get::<FairyGuiRoot>(owner)
        .unwrap()
        .asset
        .clone();
    let standalone = app
        .world_mut()
        .spawn(FairyGuiRoot::new(asset, "chatLeft"))
        .id();
    app.update();
    let mut state = SystemState::<GuiQuery>::new(app.world_mut());
    let msg = state
        .get(app.world())
        .unwrap()
        .child_by_name(standalone, "msg")
        .unwrap();
    if let Some(mut object) = app.world_mut().gui_mut(msg) {
        object.set_text("Hello")
    }
    app.update();
    if let Some(mut object) = app.world_mut().gui_mut(msg) {
        object.set_text("A much longer replacement")
    }
    // A stale/HiDPI node must never overwrite the synchronous logical size.
    app.world_mut().entity_mut(msg).insert(ComputedNode {
        size: Vec2::splat(4000.),
        inverse_scale_factor: 0.5,
        ..default()
    });
    app.update();
    let mut state = SystemState::<GuiQuery>::new(app.world_mut());
    let after = state
        .get(app.world())
        .unwrap()
        .transform(msg)
        .unwrap()
        .size();
    assert!(after.x > before.x && after.x < 663.);
    assert_eq!(after.y, before.y);
    if let Some(mut object) = app.world_mut().gui_mut(msg) {
        object.set_text(String::new())
    }
    app.update();
    let mut state = SystemState::<GuiQuery>::new(app.world_mut());
    assert_eq!(
        state
            .get(app.world())
            .unwrap()
            .transform(msg)
            .unwrap()
            .size(),
        Vec2::ZERO
    );
}

#[test]
fn automatic_text_size_and_relations_are_current_before_the_first_initialize() {
    #[derive(Resource, Default)]
    struct Initial(usize);
    fn inspect(
        roots: Query<(Entity, &FairyGuiRoot), Added<GuiRootView>>,
        gui: GuiQuery,
        nodes: Query<&Node>,
        mut initial: ResMut<Initial>,
    ) {
        for (owner, source) in &roots {
            if source.item_name != "chatLeft" {
                continue;
            }
            let text = gui.child_by_name(owner, "msg").unwrap();
            let bubble = gui.child_by_name(owner, "n0").unwrap();
            assert_eq!(gui.transform(text).unwrap().size(), Vec2::ZERO);
            assert_eq!(gui.transform(bubble).unwrap().size(), Vec2::new(37., 27.));
            let node = nodes.get(text).unwrap();
            assert_eq!((node.width, node.height), (Val::Px(0.), Val::Px(0.)));
            initial.0 += 1;
        }
    }
    let (mut app, owner, _, font) = fixture();
    load_font(&mut app, &font);
    app.init_resource::<Initial>()
        .add_systems(Update, inspect.in_set(GuiSystems::Initialize));
    let asset = app
        .world()
        .get::<FairyGuiRoot>(owner)
        .unwrap()
        .asset
        .clone();
    app.world_mut().spawn(FairyGuiRoot::new(asset, "chatLeft"));
    app.update();
    assert_eq!(app.world().resource::<Initial>().0, 1);
}

#[test]
fn initialize_and_post_layout_text_edits_measure_in_the_same_frame_without_an_ensure_command() {
    #[derive(Resource)]
    struct Target(Entity);
    #[derive(Resource, Default)]
    struct Observed(bool);
    fn initialize(
        target: Res<Target>,
        gui: GuiQuery,
        _commands: Commands,
        mut gui_edit: crate::GuiMut,
    ) {
        if let Some(text) = gui.child_by_name(target.0, "msg") {
            gui_edit.edit(text, |object: &mut crate::GuiObjectMut| {
                object.set_text("Long message 中文 ".repeat(40))
            });
        }
    }
    fn post_layout(
        target: Res<Target>,
        gui: GuiQuery,
        mut observed: ResMut<Observed>,
        _commands: Commands,
        mut gui_edit: crate::GuiMut,
    ) {
        if let Some(text) = gui.child_by_name(target.0, "msg") {
            assert!(gui.transform(text).unwrap().size().y > 100.);
            observed.0 = true;
            gui_edit.edit(text, |object: &mut crate::GuiObjectMut| {
                object.set_text("Short")
            });
        }
    }
    let (mut app, owner, _, font) = fixture();
    load_font(&mut app, &font);
    let asset = app
        .world()
        .get::<FairyGuiRoot>(owner)
        .unwrap()
        .asset
        .clone();
    let root = app
        .world_mut()
        .spawn(FairyGuiRoot::new(asset, "chatLeft"))
        .id();
    app.insert_resource(Target(root))
        .init_resource::<Observed>()
        .add_systems(Update, initialize.in_set(GuiSystems::Initialize))
        .add_systems(Update, post_layout.in_set(GuiSystems::PostLayout));
    app.update();
    assert!(app.world().resource::<Observed>().0);
    let mut queries = SystemState::<GuiQuery>::new(app.world_mut());
    let gui = queries.get(app.world()).unwrap();
    let text = gui.child_by_name(root, "msg").unwrap();
    let bubble = gui.child_by_name(root, "n0").unwrap();
    let size = gui.transform(text).unwrap().size();
    assert!(size.x > 10. && size.x < 150. && size.y < 50.);
    assert_eq!(
        gui.transform(bubble).unwrap().size(),
        size + Vec2::new(37., 27.)
    );
    let node = app.world().get::<Node>(text).unwrap();
    assert_eq!(
        (node.width, node.height),
        (Val::Px(size.x), Val::Px(size.y))
    );
}

#[test]
fn automatic_height_keeps_width_and_fixed_text_keeps_exported_bounds() {
    let (mut app, _, _, font) = fixture();
    load_font(&mut app, &font);
    let asset = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .add(FuiAsset {
            package: FuiPackage::parse(
                "Basics",
                include_bytes!("../../fairygui-demo/assets/ui/Basics.fui"),
            )
            .unwrap(),
            res_key: "ui/Basics".into(),
        });
    let owner = app
        .world_mut()
        .spawn(FairyGuiRoot::new(asset, "Demo_Text"))
        .id();
    app.update();
    let (height, fixed) = {
        let mut queries = SystemState::<GuiQuery>::new(app.world_mut());
        let gui = queries.get(app.world()).unwrap();
        let height = gui.child_by_name(owner, "n24").unwrap();
        assert_eq!(gui.transform(height).unwrap().size(), Vec2::new(299., 0.));
        (height, gui.child_by_name(owner, "n2").unwrap())
    };
    for text in ["Repeated text 中文 ".repeat(30), String::new()] {
        if let Some(mut object) = app.world_mut().gui_mut(height) {
            object.set_text(text.clone())
        }
        if let Some(mut object) = app.world_mut().gui_mut(fixed) {
            object.set_text(text.clone())
        }
        app.update();
        let size = app.world().get::<GuiTransform>(height).unwrap().size();
        assert_eq!(size.x, 299.);
        if text.is_empty() {
            assert_eq!(size.y, 0.);
        } else {
            assert!(size.y > 100.);
        }
        assert_eq!(
            app.world().get::<GuiTransform>(fixed).unwrap().size(),
            Vec2::new(337., 50.)
        );
    }
}

#[test]
fn bitmap_measurement_refreshes_registration_without_asset_changes_and_waits_for_selected_copy() {
    let (mut app, _, _, _) = fixture();
    let package = FuiPackage::parse(
        "BitmapText",
        include_bytes!("../../fairygui-core/tests/fixtures/BitmapText.fui"),
    )
    .unwrap();
    let first = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .add(FuiAsset {
            package: package.clone(),
            res_key: "first/Basics".into(),
        });
    let second = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .add(FuiAsset {
            package: package.clone(),
            res_key: "second/Basics".into(),
        });
    app.update();
    let first_in_assets = app
        .world()
        .resource::<Assets<FuiAsset>>()
        .iter()
        .find(|(_, asset)| asset.package.id() == package.id())
        .unwrap()
        .0;
    let selected = if first_in_assets == first.id() {
        second
    } else {
        first
    };
    let expected = app
        .world()
        .resource::<Assets<FuiAsset>>()
        .get(&selected)
        .unwrap()
        .res_key
        .clone();
    let revision = app
        .world()
        .non_send::<GuiRuntime>()
        .text_measurer
        .borrow()
        .revision;
    app.world_mut()
        .non_send_mut::<GuiRuntime>()
        .register_package(selected.clone(), &package);
    app.update();
    let resolve = |app: &App| {
        let runtime = app.world().non_send::<GuiRuntime>();
        let measure = runtime.text_measurer.borrow();
        text_fonts::resolve_bitmap_font(
            None,
            templates::PackageAssets {
                assets: &measure.packages,
                registry: &measure.package_registry,
                handles: &measure.package_handles,
            },
            "ui://BitmapText/HitNumber",
            &default(),
        )
        .map(|(source, _)| source.res_key.clone())
    };
    assert_eq!(resolve(&app).as_deref(), Some(expected.as_str()));
    assert!(
        app.world()
            .non_send::<GuiRuntime>()
            .text_measurer
            .borrow()
            .revision
            > revision
    );
    let removed = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .remove(selected.id())
        .unwrap();
    app.update();
    assert_eq!(
        resolve(&app),
        None,
        "do not fall back to an unregistered duplicate"
    );
    app.world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .insert(selected.id(), removed)
        .unwrap();
    app.update();
    assert_eq!(resolve(&app).as_deref(), Some(expected.as_str()));
}

#[test]
fn new_ecs_root_registers_its_bitmap_package_before_first_view_measurement() {
    let (mut app, _, _, _) = fixture();
    let package = FuiPackage::parse(
        "BitmapText",
        include_bytes!("../../fairygui-core/tests/fixtures/BitmapText.fui"),
    )
    .unwrap();
    let first = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .add(FuiAsset {
            package: package.clone(),
            res_key: "first/Basics".into(),
        });
    let second = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .add(FuiAsset {
            package: package.clone(),
            res_key: "second/Basics".into(),
        });
    let first_in_assets = app
        .world()
        .resource::<Assets<FuiAsset>>()
        .iter()
        .find(|(_, asset)| asset.package.id() == package.id())
        .unwrap()
        .0;
    let selected = if first_in_assets == first.id() {
        second
    } else {
        first
    };
    let expected = app
        .world()
        .resource::<Assets<FuiAsset>>()
        .get(&selected)
        .unwrap()
        .res_key
        .clone();
    // No explicit register_package call: root materialization must update the snapshot.
    let owner = app
        .world_mut()
        .spawn(FairyGuiRoot::new(selected, "Demo_Text"))
        .id();
    app.update();
    assert!(app.world().get::<GuiRootView>(owner).is_some());
    let runtime = app.world().non_send::<GuiRuntime>();
    let measure = runtime.text_measurer.borrow();
    let (_, source, _) = (templates::PackageAssets {
        assets: &measure.packages,
        registry: &measure.package_registry,
        handles: &measure.package_handles,
    })
    .resolve("ui://BitmapText/HitNumber")
    .unwrap();
    assert_eq!(
        source.res_key, expected,
        "first-frame measurement must share the root's registered source"
    );
}

#[test]
fn inline_package_measurement_waits_for_registered_images_and_movies_to_return() {
    let (mut app, _, _, _) = fixture();
    let package = FuiPackage::parse(
        "Bag",
        include_bytes!("../../fairygui-core/tests/fixtures/Bag.fui"),
    )
    .unwrap();
    let selected = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .add(FuiAsset {
            package: package.clone(),
            res_key: "selected/Bag".into(),
        });
    let _duplicate = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .add(FuiAsset {
            package: package.clone(),
            res_key: "duplicate/Bag".into(),
        });
    app.world_mut()
        .non_send_mut::<GuiRuntime>()
        .register_package(selected.clone(), &package);
    let sources: Vec<_> = [
        fairygui_core::package::PackageItemType::Image,
        fairygui_core::package::PackageItemType::MovieClip,
    ]
    .into_iter()
    .map(|kind| {
        let (index, item) = package
            .items()
            .iter()
            .enumerate()
            .find(|(_, item)| item.item_type == kind && !item.name.is_empty())
            .unwrap();
        let size = if kind == fairygui_core::package::PackageItemType::MovieClip {
            Vec2::new(item.width, item.height)
        } else {
            let sprite = package.sprite_for(index).unwrap();
            Vec2::new(sprite.original_size.x, sprite.original_size.y)
        };
        (
            format!("ui://{}{}", package.id(), item.id),
            format!("ui://{}/{}", package.name(), item.name),
            size,
        )
    })
    .collect();
    app.update();
    let check = |app: &App, present: bool| {
        let runtime = app.world().non_send::<GuiRuntime>();
        let measure = runtime.text_measurer.borrow();
        for (canonical, name, expected) in &sources {
            for url in [canonical, name] {
                assert_eq!(
                    measure.image_size(None, url, default()),
                    present.then_some(*expected)
                );
            }
        }
    };
    check(&app, true);
    let removed = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .remove(selected.id())
        .unwrap();
    app.update();
    check(&app, false);
    assert!(
        app.world()
            .resource::<Assets<FuiAsset>>()
            .get(&_duplicate)
            .is_some()
    );
    app.world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .insert(selected.id(), removed)
        .unwrap();
    app.update();
    check(&app, true);
}
