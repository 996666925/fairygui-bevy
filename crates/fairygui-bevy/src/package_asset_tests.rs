use super::*;
use fairygui_core::package::{ObjectType, PackageItemType};

fn fixture(
    bytes: &[u8],
) -> (
    App,
    FuiPackage,
    Handle<FuiAsset>,
    Handle<FuiAsset>,
    GObjectId,
    Entity,
) {
    let package = FuiPackage::parse("fixture", bytes).unwrap();
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()))
        .init_asset::<FuiAsset>()
        .init_asset::<Image>()
        .init_asset::<Font>()
        .init_resource::<GuiFont>();
    let mut handles = Vec::new();
    for path in ["copy-a/Package", "copy-b/Package"] {
        handles.push(
            app.world_mut()
                .resource_mut::<Assets<FuiAsset>>()
                .add(FuiAsset {
                    package: package.clone(),
                    res_key: path.into(),
                }),
        );
    }
    // Select the copy that a raw Assets iteration will NOT choose first.
    let first = app
        .world()
        .resource::<Assets<FuiAsset>>()
        .iter()
        .next()
        .unwrap()
        .0;
    let selected = handles.iter().find(|h| h.id() != first).unwrap().clone();
    let other = handles.iter().find(|h| h.id() == first).unwrap().clone();
    let mut runtime = GuiRuntime::default();
    runtime.register_package(selected.clone(), &package);
    runtime.register_package(other.clone(), &package);
    let loader = runtime.store.create(ObjectType::Loader);
    runtime.store.attach_to_stage(loader);
    runtime.store.set_size(loader, 200., 100.);
    let entity = app
        .world_mut()
        .spawn((GObjectRef(loader), Node::default(), Visibility::Inherited))
        .id();
    runtime.entities.insert(loader, entity);
    app.insert_non_send(runtime).add_systems(
        Update,
        (
            sync_movie_sources,
            sync_loader_components,
            sync_loader_status,
            spawn_pending_objects,
            content::sync_content_layout,
            sync_dirty,
            sync_stage_hierarchy,
            loader_status::sync_loader_states,
        )
            .chain(),
    );
    (app, package, selected, other, loader, entity)
}
fn urls(package: &FuiPackage, index: usize) -> [String; 2] {
    let item = package.item(index).unwrap();
    [
        format!("ui://{}{}", package.id(), item.id),
        format!("ui://{}/{}", package.name(), item.name),
    ]
}
fn selected_path(app: &App, selected: &Handle<FuiAsset>, file: &str) -> String {
    app.world()
        .resource::<Assets<FuiAsset>>()
        .get(selected)
        .unwrap()
        .resolve_asset_path(file)
}
#[test]
fn loader_images_and_status_use_registered_copy_for_both_url_forms() {
    let (mut app, package, selected, _other, loader, entity) = fixture(include_bytes!(
        "../../fairygui-core/tests/fixtures/Basics.fui"
    ));
    let index = package
        .items()
        .iter()
        .enumerate()
        .find(|(i, item)| {
            item.item_type == PackageItemType::Image
                && !item.name.is_empty()
                && package.sprite_for(*i).is_some()
        })
        .unwrap()
        .0;
    for url in urls(&package, index) {
        app.world_mut()
            .non_send_mut::<GuiRuntime>()
            .store
            .apply_icon_to(loader, &url);
        app.update();
        let visual = app
            .world()
            .get::<MovieSource>(entity)
            .unwrap()
            .visual
            .unwrap();
        let image = app.world().get::<ImageNode>(visual).unwrap().image.clone();
        let atlas = package.sprite_for(index).unwrap().atlas_item;
        let expected = selected_path(
            &app,
            &selected,
            package.item(atlas).unwrap().file.as_deref().unwrap(),
        );
        assert_eq!(
            app.world()
                .resource::<AssetServer>()
                .get_path(image.id())
                .unwrap()
                .to_string(),
            expected
        );
        app.world_mut()
            .resource_mut::<Assets<Image>>()
            .insert(image.id(), Image::default())
            .unwrap();
        app.update();
        assert_eq!(
            app.world().get::<GuiLoaderState>(entity),
            Some(&GuiLoaderState::Ready)
        );
    }
}
#[test]
fn loader_movies_use_registered_atlas_and_status_for_both_url_forms() {
    let (mut app, package, selected, _other, loader, entity) =
        fixture(include_bytes!("../../fairygui-core/tests/fixtures/Bag.fui"));
    let index = package
        .items()
        .iter()
        .position(|item| item.item_type == PackageItemType::MovieClip && !item.name.is_empty())
        .unwrap();
    for url in urls(&package, index) {
        app.world_mut()
            .non_send_mut::<GuiRuntime>()
            .store
            .apply_icon_to(loader, &url);
        app.update();
        let visual = app
            .world()
            .get::<MovieSource>(entity)
            .unwrap()
            .visual
            .unwrap();
        let image = app.world().get::<ImageNode>(visual).unwrap().image.clone();
        let frame = app
            .world()
            .get::<crate::movie::MovieClipPlayer>(entity)
            .unwrap()
            .current()
            .unwrap();
        let expected = selected_path(
            &app,
            &selected,
            package
                .item(frame.atlas_item)
                .unwrap()
                .file
                .as_deref()
                .unwrap(),
        );
        assert_eq!(
            app.world()
                .resource::<AssetServer>()
                .get_path(image.id())
                .unwrap()
                .to_string(),
            expected
        );
        app.world_mut()
            .resource_mut::<Assets<Image>>()
            .insert(image.id(), Image::default())
            .unwrap();
        app.update();
        assert_eq!(
            app.world().get::<GuiLoaderState>(entity),
            Some(&GuiLoaderState::Ready)
        );
    }
}
#[test]
fn component_loaders_and_error_signs_share_the_registered_asset() {
    let (mut app, package, selected, _other, loader, _entity) = fixture(include_bytes!(
        "../../fairygui-core/tests/fixtures/Basics.fui"
    ));
    let index = package.item_index_by_name("Component12").unwrap();
    for url in urls(&package, index) {
        app.world_mut()
            .non_send_mut::<GuiRuntime>()
            .store
            .apply_icon_to(loader, &url);
        app.update();
        let runtime = app.world().non_send::<GuiRuntime>();
        let content = runtime.loader_component(loader).unwrap();
        assert_eq!(runtime.object_assets.get(&content), Some(&selected));
        assert_eq!(
            runtime.loader_load_state(loader),
            Some(GuiLoaderState::Ready)
        );
    }
    {
        let mut runtime = app.world_mut().non_send_mut::<GuiRuntime>();
        runtime.set_loader_error_sign(Some("ui://Basics/PopupMenuItem"));
        runtime.store.apply_icon_to(loader, "ui://Missing/Item");
    }
    app.update();
    let runtime = app.world().non_send::<GuiRuntime>();
    let sign = runtime.loader_error_sign(loader).unwrap();
    assert_eq!(runtime.object_assets.get(&sign), Some(&selected));
}
#[test]
fn registered_missing_asset_does_not_fall_back_to_an_unregistered_copy() {
    let (mut app, package, selected, _other, loader, entity) = fixture(include_bytes!(
        "../../fairygui-core/tests/fixtures/Basics.fui"
    ));
    app.world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .remove(selected.id());
    app.world_mut()
        .non_send_mut::<GuiRuntime>()
        .store
        .apply_icon_to(loader, "ui://Basics/Component12");
    app.update();
    assert!(
        app.world()
            .non_send::<GuiRuntime>()
            .loader_component(loader)
            .is_none()
    );
    assert_eq!(
        app.world().get::<GuiLoaderState>(entity),
        Some(&GuiLoaderState::Failed(GuiLoaderFailure::MissingResource))
    );
    app.world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .insert(
            selected.id(),
            FuiAsset {
                package,
                res_key: "restored/Package".into(),
            },
        )
        .unwrap();
    app.update();
    let runtime = app.world().non_send::<GuiRuntime>();
    let content = runtime.loader_component(loader).unwrap();
    assert_eq!(runtime.object_assets.get(&content), Some(&selected));
    assert_eq!(
        runtime.loader_load_state(loader),
        Some(GuiLoaderState::Ready)
    );
}

#[test]
fn first_loader_view_uses_the_registered_package_before_any_source_update() {
    for kind in [
        PackageItemType::Image,
        PackageItemType::MovieClip,
        PackageItemType::Component,
    ] {
        let bytes: &[u8] = if kind == PackageItemType::MovieClip {
            include_bytes!("../../fairygui-core/tests/fixtures/Bag.fui")
        } else {
            include_bytes!("../../fairygui-core/tests/fixtures/Basics.fui")
        };
        let (mut app, package, selected, _other, loader, old_view) = fixture(bytes);
        let index = if kind == PackageItemType::Component {
            package.item_index_by_name("Component12").unwrap()
        } else {
            package
                .items()
                .iter()
                .position(|item| item.item_type == kind && !item.name.is_empty())
                .unwrap()
        };
        let url = urls(&package, index)[0].clone();
        {
            let mut runtime = app.world_mut().non_send_mut::<GuiRuntime>();
            runtime.entities.remove(&loader);
            runtime.store.apply_icon_to(loader, &url);
            runtime.queue_subtree(loader);
        }
        app.world_mut().entity_mut(old_view).despawn();
        app.update();
        let runtime = app.world().non_send::<GuiRuntime>();
        let view = runtime.entity_of(loader).unwrap();
        let source = app.world().get::<MovieSource>(view).unwrap();
        assert_eq!(source.url, url);
        let image_view = if kind == PackageItemType::Component {
            let component = runtime.loader_component(loader).unwrap();
            assert_eq!(runtime.object_assets.get(&component), Some(&selected));
            let background = runtime.store.child_by_name(component, "n9").unwrap();
            runtime.entity_of(background).unwrap()
        } else {
            source.visual.unwrap()
        };
        let image = app.world().get::<ImageNode>(image_view).unwrap();
        let path = app
            .world()
            .resource::<AssetServer>()
            .get_path(image.image.id())
            .unwrap();
        let prefix = app
            .world()
            .resource::<Assets<FuiAsset>>()
            .get(&selected)
            .unwrap()
            .res_key
            .split('/')
            .next()
            .unwrap();
        assert!(
            path.to_string().starts_with(&format!("{prefix}/")),
            "first view used {path}, expected {prefix}, kind {kind:?}"
        );
    }
}
