use super::*;
use crate::prelude::*;
use fairygui_core::package::PackageItemType;

#[derive(Resource)]
struct FixtureAssets {
    _handles: Vec<Handle<FuiAsset>>,
}

fn fixture(bitmap: bool, register: bool) -> (App, Handle<FuiAsset>, FuiPackage) {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        FairyGuiPlugin,
    ))
    .init_resource::<Assets<Font>>()
    .init_resource::<ButtonInput<MouseButton>>()
    .add_message::<bevy::input::mouse::MouseWheel>();
    let mut handles = Vec::new();
    if bitmap {
        let font = app
            .world_mut()
            .resource_mut::<Assets<FuiAsset>>()
            .add(FuiAsset {
                package: FuiPackage::parse(
                    "Basics",
                    include_bytes!("../../fairygui-core/tests/fixtures/BitmapText.fui"),
                )
                .unwrap(),
                res_key: "font/Basics".into(),
            });
        handles.push(font);
    }
    let package = FuiPackage::parse(
        "Bag",
        include_bytes!("../../fairygui-core/tests/fixtures/Bag.fui"),
    )
    .unwrap();
    let first = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .add(FuiAsset {
            package: package.clone(),
            res_key: "aaa/Bag".into(),
        });
    let second = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .add(FuiAsset {
            package: package.clone(),
            res_key: "aaa/Bag".into(),
        });
    handles.extend([first.clone(), second.clone()]);
    app.insert_resource(FixtureAssets { _handles: handles });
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
    app.world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .get_mut(&selected)
        .unwrap()
        .res_key = "zzz/Bag".into();
    if register {
        app.world_mut()
            .non_send_mut::<GuiRuntime>()
            .register_package(selected.clone(), &package);
    }
    (app, selected, package)
}

fn images(app: &mut App, owner: Entity) -> Vec<Entity> {
    let view = app.world().get::<GuiRootView>(owner).unwrap().0;
    let parts: Vec<_> = if let Some(parts) = app.world().get::<InlineImageParts>(view) {
        parts.iter().collect()
    } else {
        app.world()
            .get::<Children>(view)
            .map(|children| children.iter().collect())
            .unwrap_or_default()
    };
    parts
        .into_iter()
        .filter(|&part| app.world().get::<ImageNode>(part).is_some())
        .collect()
}

#[test]
fn registered_inline_image_and_movie_sources_match_on_first_frame_unload_and_restore() {
    for bitmap in [false, true] {
        for kind in [PackageItemType::Image, PackageItemType::MovieClip] {
            let (mut app, selected, package) = fixture(bitmap, true);
            let item = package
                .items()
                .iter()
                .find(|item| item.item_type == kind && !item.name.is_empty())
                .unwrap();
            let urls = [
                format!("ui://{}{}", package.id(), item.id),
                format!("ui://{}/{}", package.name(), item.name),
            ];
            let owner = app
                .world_mut()
                .spawn((
                    FairyGuiRoot::from_type(fairygui_core::package::ObjectType::Text)
                        .with_size(Vec2::new(1000., 400.)),
                    GuiText(format!(
                        "<a href='event:asset'><img src='{}'/><img src='{}'/></a>",
                        urls[0], urls[1]
                    )),
                    GuiTextFormat {
                        html_enabled: true,
                        font: bitmap.then(|| "ui://BitmapText/HitNumber".into()),
                        ..default()
                    },
                ))
                .id();
            app.update();
            let view = app.world().get::<GuiRootView>(owner).unwrap().0;
            assert_eq!(
                app.world()
                    .get::<bitmap_rich_text::BitmapRichText>(view)
                    .is_some(),
                bitmap
            );
            let check = |app: &mut App| {
                let parts = images(app, owner);
                assert_eq!(parts.len(), 2, "bitmap={bitmap}, kind={kind:?}");
                for &part in &parts {
                    let node = app.world().get::<ImageNode>(part).unwrap();
                    let path = app
                        .world()
                        .resource::<AssetServer>()
                        .get_path(node.image.id())
                        .unwrap();
                    assert!(path.to_string().starts_with("zzz/Bag"), "{path}");
                    assert_eq!(
                        app.world().get::<InlineMovieClipPlayer>(part).is_some(),
                        kind == PackageItemType::MovieClip
                    );
                }
                parts
            };
            check(&mut app);
            app.update();
            let stable = check(&mut app);
            app.update();
            assert_eq!(images(&mut app, owner), stable);
            let removed = app
                .world_mut()
                .resource_mut::<Assets<FuiAsset>>()
                .remove(selected.id())
                .unwrap();
            app.update();
            assert!(
                app.world()
                    .resource::<Assets<FuiAsset>>()
                    .iter()
                    .any(|(_, asset)| asset.res_key == "aaa/Bag")
            );
            assert!(
                images(&mut app, owner).is_empty(),
                "missing registered source must not borrow the remaining duplicate"
            );
            assert!(
                stable
                    .iter()
                    .all(|&part| app.world().get_entity(part).is_err())
            );
            app.world_mut()
                .resource_mut::<Assets<FuiAsset>>()
                .insert(selected.id(), removed)
                .unwrap();
            app.update();
            let restored = check(&mut app);
            app.world_mut().despawn(owner);
            app.update();
            assert!(app.world().get::<GuiRootView>(owner).is_none());
            assert!(
                restored
                    .iter()
                    .all(|&part| app.world().get_entity(part).is_err())
            );
        }
    }
}

#[test]
fn registering_inline_package_rebinds_existing_views_without_editing_text_or_assets() {
    for bitmap in [false, true] {
        let (mut app, selected, package) = fixture(bitmap, false);
        let item = package
            .items()
            .iter()
            .find(|item| item.item_type == PackageItemType::Image && !item.name.is_empty())
            .unwrap();
        let source = format!("ui://{}/{}", package.name(), item.name);
        let owner = app
            .world_mut()
            .spawn((
                FairyGuiRoot::from_type(fairygui_core::package::ObjectType::Text)
                    .with_size(Vec2::new(800., 400.)),
                GuiText(format!("<img src='{source}'/>")),
                GuiTextFormat {
                    html_enabled: true,
                    font: bitmap.then(|| "ui://BitmapText/HitNumber".into()),
                    ..default()
                },
            ))
            .id();
        app.update();
        let before = images(&mut app, owner);
        assert_eq!(before.len(), 1);
        let path = app
            .world()
            .resource::<AssetServer>()
            .get_path(app.world().get::<ImageNode>(before[0]).unwrap().image.id())
            .unwrap();
        assert!(path.to_string().starts_with("aaa/Bag"), "{path}");
        app.world_mut()
            .non_send_mut::<GuiRuntime>()
            .register_package(selected, &package);
        app.update();
        let after = images(&mut app, owner);
        assert_eq!(after.len(), 1);
        assert!(
            before
                .iter()
                .all(|&part| app.world().get_entity(part).is_err())
        );
        let path = app
            .world()
            .resource::<AssetServer>()
            .get_path(app.world().get::<ImageNode>(after[0]).unwrap().image.id())
            .unwrap();
        assert!(path.to_string().starts_with("zzz/Bag"), "{path}");
        // Even an explicit URL matching the object's own package must use the registry.
        let assets = app.world().resource::<Assets<FuiAsset>>();
        let runtime = app.world().non_send::<GuiRuntime>();
        let own = assets
            .iter()
            .find(|(_, asset)| asset.res_key == "aaa/Bag")
            .unwrap()
            .1;
        assert_eq!(
            image_source(Some(own), runtime.package_assets(assets), &source)
                .unwrap()
                .0
                .res_key,
            "zzz/Bag"
        );
        assert_eq!(
            image_source(Some(own), runtime.package_assets(assets), &item.name)
                .unwrap()
                .0
                .res_key,
            "aaa/Bag"
        );
    }
}
