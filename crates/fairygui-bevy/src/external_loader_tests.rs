use super::*;
use bevy::asset::io::{AssetSourceBuilder, file::FileAssetReader};
use fairygui_core::{Size, package::ObjectType};

const IMAGE_ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

fn fixture(url: &str, with_package: bool) -> (App, GObjectId) {
    let mut app = App::new();
    app.register_asset_source(
        "shared",
        AssetSourceBuilder::new(|| Box::new(FileAssetReader::new(IMAGE_ROOT))),
    )
    .add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin {
            file_path: IMAGE_ROOT.into(),
            ..default()
        },
    ))
    .init_asset::<FuiAsset>()
    .init_asset::<Image>()
    .init_asset::<Font>()
    .register_asset_loader(bevy::image::ImageLoader::new(
        bevy::image::CompressedImageFormats::NONE,
    ));
    let mut gui = GuiRuntime::default();
    let loader = if with_package {
        let package = FuiPackage::parse(
            "Basics",
            include_bytes!("../../fairygui-core/tests/fixtures/Basics.fui"),
        )
        .unwrap();
        let handle = app
            .world_mut()
            .resource_mut::<Assets<FuiAsset>>()
            .add(FuiAsset {
                package: package.clone(),
                res_key: "unrelated/owner/Basics".into(),
            });
        let root = gui.create_root(handle, &package, "Demo_Loader").unwrap();
        gui.store
            .child_by_name(gui.root_object(root).unwrap(), "n2")
            .unwrap()
    } else {
        let loader = gui.store.create(ObjectType::Loader);
        gui.store.attach_to_stage(loader);
        let entity = app
            .world_mut()
            .spawn((GObjectRef(loader), Node::default(), Visibility::Inherited))
            .id();
        gui.entities.insert(loader, entity);
        loader
    };
    gui.store.apply_icon_to(loader, url);
    gui.store.set_loader_auto_size(loader, true);
    app.insert_non_send(gui).add_systems(
        Update,
        (
            sync_movie_sources,
            sync_loader_status,
            spawn_pending_roots,
            spawn_pending_objects,
            content::sync_content_layout,
            sync_dirty,
            sync_stage_hierarchy,
            loader_status::sync_loader_states,
        )
            .chain(),
    );
    (app, loader)
}

fn view(app: &App, loader: GObjectId) -> Entity {
    app.world()
        .non_send::<GuiRuntime>()
        .entity_of(loader)
        .unwrap()
}
fn visual(app: &App, loader: GObjectId) -> Entity {
    app.world()
        .get::<MovieSource>(view(app, loader))
        .unwrap()
        .visual
        .unwrap()
}
fn wait_for_ready(app: &mut App, loader: GObjectId) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        app.update();
        if app
            .world()
            .non_send::<GuiRuntime>()
            .loader_load_state(loader)
            == Some(GuiLoaderState::Ready)
        {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "external loader did not become ready"
        );
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

#[test]
fn external_loader_paths_load_from_the_asset_root_and_custom_sources_with_or_without_a_package() {
    for with_package in [true, false] {
        for path in [
            "inline-animation.png",
            "nested/second.png",
            "shared://inline-animation.png",
        ] {
            let (mut app, loader) = fixture(path, with_package);
            wait_for_ready(&mut app, loader);
            let entity = view(&app, loader);
            let visual = visual(&app, loader);
            let image = app.world().get::<ImageNode>(visual).unwrap();
            let actual = app
                .world()
                .resource::<AssetServer>()
                .get_path(image.image.id())
                .unwrap();
            assert_eq!(
                actual,
                bevy::asset::AssetPath::parse(path),
                "package={with_package}"
            );
            assert_eq!(
                app.world().get::<GuiLoaderState>(entity),
                Some(&GuiLoaderState::Ready)
            );
            assert_eq!(
                app.world()
                    .non_send::<GuiRuntime>()
                    .store
                    .object(loader)
                    .unwrap()
                    .size(),
                Size::new(8., 4.)
            );
            assert_eq!(
                app.world().get::<Visibility>(visual),
                Some(&Visibility::Inherited)
            );
            assert!(
                app.world()
                    .resource::<AssetServer>()
                    .get_handle::<Image>(format!("unrelated/owner/{path}"))
                    .is_none()
            );
            for _ in 0..20 {
                app.update();
            }
            assert_eq!(view(&app, loader), entity);
            assert_eq!(self::visual(&app, loader), visual);
            if !with_package {
                assert!(app.world().resource::<Assets<FuiAsset>>().is_empty());
            }
        }
    }
}

#[test]
fn ready_external_loader_textures_are_used_by_the_first_materialized_view() {
    let path = "shared://already-loaded.png";
    let (mut app, loader) = fixture(path, true);
    let handle: Handle<Image> = app.world().resource::<AssetServer>().load(path);
    let mut image = Image::default();
    image.resize(bevy::render::render_resource::Extent3d {
        width: 64,
        height: 32,
        depth_or_array_layers: 1,
    });
    app.world_mut()
        .resource_mut::<Assets<Image>>()
        .insert(handle.id(), image)
        .unwrap();
    app.update();
    let visual = visual(&app, loader);
    assert_eq!(app.world().get::<ImageNode>(visual).unwrap().image, handle);
    assert_eq!(
        app.world().get::<GuiLoaderState>(view(&app, loader)),
        Some(&GuiLoaderState::Ready)
    );
    assert_eq!(
        app.world()
            .non_send::<GuiRuntime>()
            .store
            .object(loader)
            .unwrap()
            .size(),
        Size::new(64., 32.)
    );
}

#[test]
fn late_external_results_cannot_restore_a_replaced_or_cleared_loader_url() {
    let (mut app, loader) = fixture("missing-old.png", false);
    app.update();
    let entity = view(&app, loader);
    let old = visual(&app, loader);
    let old_handle = app.world().get::<ImageNode>(old).unwrap().image.clone();
    app.world_mut()
        .non_send_mut::<GuiRuntime>()
        .store
        .apply_icon_to(loader, "shared://inline-animation.png");
    wait_for_ready(&mut app, loader);
    let current = visual(&app, loader);
    assert!(app.world().get_entity(old).is_err());
    app.world_mut()
        .resource_mut::<Assets<Image>>()
        .insert(old_handle.id(), Image::default())
        .unwrap();
    app.update();
    assert_eq!(visual(&app, loader), current);
    assert_eq!(view(&app, loader), entity);
    assert_eq!(
        app.world()
            .non_send::<GuiRuntime>()
            .store
            .object(loader)
            .unwrap()
            .size(),
        Size::new(8., 4.)
    );
    app.world_mut()
        .non_send_mut::<GuiRuntime>()
        .store
        .apply_icon_to(loader, "");
    app.update();
    assert!(app.world().get_entity(current).is_err());
    assert_eq!(
        app.world().get::<GuiLoaderState>(entity),
        Some(&GuiLoaderState::Empty)
    );
    app.world_mut()
        .resource_mut::<Assets<Image>>()
        .insert(old_handle.id(), Image::default())
        .unwrap();
    app.update();
    assert!(
        app.world()
            .get::<MovieSource>(entity)
            .unwrap()
            .visual
            .is_none()
    );
}

#[test]
fn malformed_external_paths_report_image_failure_without_panicking_or_creating_visuals() {
    for path in [
        "bad#source://inline-animation.png",
        "://inline-animation.png",
        "inline-animation.png#",
    ] {
        for with_package in [true, false] {
            let (mut app, loader) = fixture(path, with_package);
            for _ in 0..3 {
                app.update();
            }
            assert_eq!(
                app.world().get::<GuiLoaderState>(view(&app, loader)),
                Some(&GuiLoaderState::Failed(GuiLoaderFailure::ImageLoad))
            );
            assert!(
                app.world()
                    .get::<MovieSource>(view(&app, loader))
                    .unwrap()
                    .visual
                    .is_none()
            );
        }
    }
}
