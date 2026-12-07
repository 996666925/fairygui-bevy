use super::FuiAsset;
use crate::{
    core::package::{FuiPackage, LoadContext, PackageItemType},
    prelude::*,
};
use bevy::{
    asset::io::{
        AssetSourceBuilder, AssetSourceId,
        memory::{Dir, MemoryAssetReader},
    },
    audio::{AudioPlayer, AudioSource},
    prelude::*,
};
use std::path::Path;

fn app() -> App {
    let files = Dir::default();
    for name in ["MainMenu.fui", "ui/MainMenu.fui", "nested/MainMenu.fui.fui"] {
        files.insert_asset(
            Path::new(name),
            include_bytes!("../../fairygui-core/tests/fixtures/MainMenu.fui").as_slice(),
        );
    }
    files.insert_asset(
        Path::new("ui/Basics.fui"),
        include_bytes!("../../fairygui-core/tests/fixtures/Basics.fui").as_slice(),
    );
    files.insert_asset(
        Path::new("ui/Bag.fui"),
        include_bytes!("../../fairygui-core/tests/fixtures/Bag.fui").as_slice(),
    );
    files.insert_asset(
        Path::new("ui/BitmapText.fui"),
        include_bytes!("../../fairygui-core/tests/fixtures/BitmapText.fui").as_slice(),
    );
    files.insert_asset(
        Path::new("ui/Basics_atlas0.png"),
        include_bytes!("../../fairygui-demo/assets/ui/Basics_atlas0.png").as_slice(),
    );
    files.insert_asset(
        Path::new("ui/Bag_atlas0.png"),
        include_bytes!("../../fairygui-demo/assets/ui/Bag_atlas0.png").as_slice(),
    );
    files.insert_asset(
        Path::new("ui/BitmapText_atlas0.png"),
        include_bytes!("../../fairygui-demo/assets/ui/Basics_atlas0.png").as_slice(),
    );
    files.insert_asset(
        Path::new("ui/Basics_gojg7u.wav"),
        include_bytes!("../../fairygui-demo/assets/ui/Basics_gojg7u.wav").as_slice(),
    );
    files.insert_asset(
        Path::new("ui/Basics_o4lt7w.wav"),
        include_bytes!("../../fairygui-demo/assets/ui/Basics_o4lt7w.wav").as_slice(),
    );
    let shared = files.clone();
    let other = files;
    let mut app = App::new();
    app.register_asset_source(
        AssetSourceId::Default,
        AssetSourceBuilder::new(|| Box::new(MemoryAssetReader::default())),
    )
    .register_asset_source(
        "shared",
        AssetSourceBuilder::new(move || {
            Box::new(MemoryAssetReader {
                root: shared.clone(),
            })
        }),
    )
    .register_asset_source(
        "other",
        AssetSourceBuilder::new(move || {
            Box::new(MemoryAssetReader {
                root: other.clone(),
            })
        }),
    )
    .add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        FairyGuiPlugin,
    ))
    .init_resource::<ButtonInput<MouseButton>>()
    .add_message::<bevy::input::mouse::MouseWheel>()
    .register_asset_loader(bevy::image::ImageLoader::new(
        bevy::image::CompressedImageFormats::NONE,
    ))
    .init_asset::<AudioSource>()
    .init_asset_loader::<bevy::audio::AudioLoader>();
    app
}

fn wait(app: &mut App, message: &str, ready: impl Fn(&mut App) -> bool) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    loop {
        app.update();
        if ready(app) {
            return;
        }
        assert!(std::time::Instant::now() < deadline, "{message}");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

fn assert_image(app: &App, handle: &Handle<Image>, path: &str) {
    let server = app.world().resource::<AssetServer>();
    assert_eq!(
        server.get_path(handle.id()).unwrap(),
        bevy::asset::AssetPath::parse(path)
    );
    assert!(app.world().resource::<Assets<Image>>().contains(handle));
}

#[test]
fn actual_fui_loading_keeps_sources_at_the_root_and_in_nested_paths() {
    let mut app = app();
    let handles: Vec<Handle<FuiAsset>> = [
        "shared://MainMenu.fui",
        "shared://ui/MainMenu.fui",
        "shared://nested/MainMenu.fui.fui",
    ]
    .into_iter()
    .map(|path| app.world().resource::<AssetServer>().load(path))
    .collect();
    wait(&mut app, "custom-source packages did not load", |app| {
        handles
            .iter()
            .all(|handle| app.world().resource::<Assets<FuiAsset>>().contains(handle))
    });
    for (handle, key) in handles.iter().zip([
        "shared://MainMenu",
        "shared://ui/MainMenu",
        "shared://nested/MainMenu.fui",
    ]) {
        let assets = app.world().resource::<Assets<FuiAsset>>();
        let asset = assets.get(handle).unwrap();
        assert_eq!(asset.res_key, key);
        let atlas = asset
            .package
            .items()
            .iter()
            .find(|item| item.item_type == PackageItemType::Atlas)
            .unwrap();
        let path = asset.resolve_asset_path(atlas.file.as_deref().unwrap());
        assert_eq!(path, format!("{key}_atlas0.png"));
    }
}

#[test]
fn ecs_images_rich_text_movies_and_audio_load_from_their_own_package_sources() {
    let mut app = app();
    let basics: Handle<FuiAsset> = app
        .world()
        .resource::<AssetServer>()
        .load("shared://ui/Basics.fui");
    let bag: Handle<FuiAsset> = app
        .world()
        .resource::<AssetServer>()
        .load("other://ui/Bag.fui");
    let raw = FuiPackage::parse(
        "Bag",
        include_bytes!("../../fairygui-core/tests/fixtures/Bag.fui"),
    )
    .unwrap();
    let (movie, frame) = raw
        .items()
        .iter()
        .enumerate()
        .find_map(|(index, item)| {
            if item.item_type != PackageItemType::MovieClip {
                return None;
            }
            let clip = raw.load_movie_clip(index, &LoadContext::none()).ok()?;
            (clip.frame_count() > 1)
                .then(|| {
                    clip.frames
                        .iter()
                        .position(|frame| frame.texture.is_some())
                        .map(|frame| (item.name.clone(), frame as i32))
                })
                .flatten()
        })
        .unwrap();
    let image_owner = app
        .world_mut()
        .spawn(GuiView::from_package(basics.clone(), "Demo_Image"))
        .id();
    let movie_owner = app
        .world_mut()
        .spawn((
            GuiView::from_package(bag, movie),
            GuiAnimationState::new(false, frame, 1.),
        ))
        .id();
    wait(
        &mut app,
        "source-owned views or images did not load",
        |app| {
            if app.world().get::<GuiReady>(image_owner).is_none()
                || app.world().get::<GuiReady>(movie_owner).is_none()
            {
                return false;
            }
            let server = app.world().resource::<AssetServer>();
            ["shared://ui/Basics_atlas0.png", "other://ui/Bag_atlas0.png"]
                .into_iter()
                .all(|path| {
                    server.get_handle::<Image>(path).is_some_and(|handle| {
                        app.world().resource::<Assets<Image>>().contains(&handle)
                    })
                })
        },
    );
    let movie_view = app.world().get::<GuiReady>(movie_owner).unwrap().0;
    let player = app
        .world()
        .get::<crate::movie::MovieClipPlayer>(movie_view)
        .unwrap();
    assert!(player.frame_count() > 1);
    assert_image(
        &app,
        player.render_frame().unwrap().0.unwrap(),
        "other://ui/Bag_atlas0.png",
    );

    let (image_url, sound_url) = {
        let assets = app.world().resource::<Assets<FuiAsset>>();
        let package = &assets.get(&basics).unwrap().package;
        let image = package
            .items()
            .iter()
            .find(|item| item.item_type == PackageItemType::Image)
            .unwrap();
        let sound = package
            .items()
            .iter()
            .find(|item| item.item_type == PackageItemType::Sound)
            .unwrap();
        (
            format!("ui://{}{}", package.id(), image.id),
            format!("ui://{}{}", package.id(), sound.id),
        )
    };
    let rich_owner = app
        .world_mut()
        .spawn((
            GuiView::from_type(ObjectType::RichText),
            GuiText::new(format!("<img src='{image_url}'>")),
        ))
        .id();
    let object = app.world().get::<GuiViewState>(image_owner).unwrap().object;
    app.world_mut()
        .non_send_mut::<GuiRuntime>()
        .store_mut()
        .queue_sound(object, sound_url, 0.5);
    wait(
        &mut app,
        "rich images or source-owned audio did not load",
        |app| {
            let ready_image = app
                .world()
                .get::<GuiReady>(rich_owner)
                .and_then(|view| app.world().get::<crate::runtime::InlineImageParts>(view.0))
                .is_some_and(|parts| {
                    parts.iter().any(|entity| {
                        app.world().get::<ImageNode>(entity).is_some_and(|image| {
                            app.world()
                                .resource::<Assets<Image>>()
                                .contains(&image.image)
                        })
                    })
                });
            let mut audio = app.world_mut().query::<&AudioPlayer>();
            ready_image
                && audio.iter(app.world()).any(|audio| {
                    app.world()
                        .resource::<Assets<AudioSource>>()
                        .contains(&audio.0)
                })
        },
    );
    let rich = app.world().get::<GuiReady>(rich_owner).unwrap().0;
    let parts = app
        .world()
        .get::<crate::runtime::InlineImageParts>(rich)
        .unwrap();
    for entity in parts.iter() {
        assert_image(
            &app,
            &app.world().get::<ImageNode>(entity).unwrap().image,
            "shared://ui/Basics_atlas0.png",
        );
    }
    let audio: Vec<_> = app
        .world_mut()
        .query::<&AudioPlayer>()
        .iter(app.world())
        .map(|audio| audio.0.clone())
        .collect();
    assert_eq!(audio.len(), 1);
    let path = app
        .world()
        .resource::<AssetServer>()
        .get_path(audio[0].id())
        .unwrap();
    assert!(path.to_string().starts_with("shared://ui/Basics_"));
    assert!(
        app.world()
            .resource::<AssetServer>()
            .get_handle::<Image>("ui/Basics_atlas0.png")
            .is_none()
    );
}

#[test]
fn bitmap_glyphs_load_the_atlas_from_the_font_packages_custom_source() {
    let mut app = app();
    let package: Handle<FuiAsset> = app
        .world()
        .resource::<AssetServer>()
        .load("shared://ui/BitmapText.fui");
    let owner = app
        .world_mut()
        .spawn(GuiView::from_package(package, "Demo_Text"))
        .id();
    wait(
        &mut app,
        "custom-source bitmap glyph textures did not load",
        |app| {
            let mut glyphs = app.world_mut().query::<&crate::runtime::BitmapGlyphs>();
            let entities: Vec<_> = glyphs
                .iter(app.world())
                .flat_map(|glyphs| glyphs.0.iter().copied())
                .collect();
            !entities.is_empty()
                && entities.iter().all(|entity| {
                    app.world().get::<ImageNode>(*entity).is_some_and(|image| {
                        app.world()
                            .resource::<Assets<Image>>()
                            .contains(&image.image)
                    })
                })
        },
    );
    assert!(app.world().get::<GuiReady>(owner).is_some());
    let images: Vec<_> = app
        .world_mut()
        .query::<&crate::runtime::BitmapGlyphs>()
        .iter(app.world())
        .flat_map(|glyphs| glyphs.0.iter().copied())
        .map(|entity| app.world().get::<ImageNode>(entity).unwrap().image.clone())
        .collect();
    assert!(!images.is_empty());
    for image in images {
        assert_image(&app, &image, "shared://ui/BitmapText_atlas0.png");
    }
}

#[test]
fn url_views_can_load_and_retain_a_package_from_a_custom_source() {
    let mut app = app();
    let view = app
        .world_mut()
        .spawn(
            GuiView::from_url("ui://Basics/Demo_Text").with_package_path("shared://ui/Basics.fui"),
        )
        .id();
    wait(&mut app, "automatic custom-source package loading", |app| {
        app.world().get::<GuiReady>(view).is_some()
    });
    let packages = app.world().resource::<Assets<FuiAsset>>();
    let (id, asset) = packages
        .iter()
        .find(|(_, asset)| asset.package.name() == "Basics")
        .unwrap();
    assert_eq!(asset.res_key, "shared://ui/Basics");
    assert_eq!(
        app.world()
            .resource::<AssetServer>()
            .get_path(id)
            .unwrap()
            .to_string(),
        "shared://ui/Basics.fui"
    );
    for _ in 0..5 {
        app.update();
    }
    assert!(app.world().resource::<Assets<FuiAsset>>().contains(id));
}

#[test]
fn automatic_package_loading_recovers_from_failure_and_honors_source_changes() {
    let mut app = app();
    let view = app
        .world_mut()
        .spawn(
            GuiView::from_url("ui://Basics/Demo_Text").with_package_path("shared://ui/Missing.fui"),
        )
        .id();
    wait(&mut app, "missing package should fail", |app| {
        app.world().get::<GuiMountState>(view) == Some(&GuiMountState::CreationFailed)
    });
    assert!(app.world().get::<GuiReady>(view).is_none());
    app.world_mut()
        .get_mut::<GuiView>(view)
        .unwrap()
        .package_path = Some("shared://ui/Basics.fui".into());
    wait(&mut app, "corrected package should load", |app| {
        app.world().get::<GuiReady>(view).is_some()
    });
    let previous = app.world().get::<GObjectRef>(view).unwrap().0;
    app.world_mut()
        .get_mut::<GuiView>(view)
        .unwrap()
        .package_path = Some("other://ui/Basics.fui".into());
    assert!(app.world_mut().gui_mut(view).is_none());
    wait(&mut app, "changed source should load", |app| {
        app.world()
            .get::<GObjectRef>(view)
            .is_some_and(|object| object.0 != previous)
    });
    let object = app.world().get::<GObjectRef>(view).unwrap().0;
    let runtime = app.world().non_send::<crate::GuiRuntime>();
    let handle = runtime.asset_handle_for(object).unwrap();
    let package = app
        .world()
        .resource::<Assets<FuiAsset>>()
        .get(&handle)
        .unwrap();
    assert_eq!(package.res_key, "other://ui/Basics");
}
