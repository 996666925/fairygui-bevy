//! `cargo run -p fairygui-demo --example asset_source [-- --smoke]`
//! Load a complete exported UI through a named Bevy asset source.
use bevy::{
    asset::io::{AssetSourceBuilder, file::FileAssetReader},
    prelude::*,
};
use fairygui_bevy::prelude::*;

fn main() {
    let mut render = bevy::render::settings::WgpuSettings::default();
    if cfg!(target_os = "windows") && std::env::var_os("WGPU_BACKEND").is_none() {
        render.backends = Some(bevy::render::settings::Backends::DX12);
    }
    let mut app = App::new();
    app.register_asset_source(
        "fairygui",
        AssetSourceBuilder::new(|| {
            Box::new(FileAssetReader::new(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/assets"
            )))
        }),
    )
    .add_plugins((
        DefaultPlugins
            .set(bevy::render::RenderPlugin {
                render_creation: render.into(),
                ..default()
            })
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "FairyGUI custom asset source".into(),
                    resolution: (1280, 800).into(),
                    ..default()
                }),
                ..default()
            }),
        FairyGuiPlugin,
    ))
    .add_systems(Startup, setup);
    if std::env::args().any(|arg| arg == "--smoke") {
        app.add_systems(PostUpdate, smoke.after(bevy::ui::UiSystems::Layout));
    }
    app.run();
}

fn setup(mut commands: Commands, server: Res<AssetServer>) {
    commands.spawn(Camera2d);
    commands.spawn(
        FairyGuiRoot::new(server.load("fairygui://ui/MainMenu.fui"), "Main").with_window_size(),
    );
}

fn smoke(
    time: Res<Time<bevy::time::Real>>,
    server: Res<AssetServer>,
    packages: Res<Assets<FuiAsset>>,
    images: Res<Assets<Image>>,
    owners: Query<(Entity, &FairyGuiRoot)>,
    views: Query<&ImageNode>,
    gui: GuiQuery,
    mut ready_frames: Local<u32>,
    mut commands: Commands,
) {
    assert!(
        time.elapsed_secs() < 120.,
        "custom asset source UI did not load"
    );
    let (owner, root) = owners.single().unwrap();
    let Some(package) = packages.get(&root.asset) else {
        return;
    };
    assert_eq!(package.res_key, "fairygui://ui/MainMenu");
    if gui.view(owner).is_none() {
        return;
    }
    let mut found = false;
    for image in &views {
        let Some(path) = server.get_path(image.image.id()) else {
            continue;
        };
        assert_eq!(path.to_string(), "fairygui://ui/MainMenu_atlas0.png");
        if !images.contains(&image.image) {
            return;
        }
        found = true;
    }
    if !found {
        return;
    }
    *ready_frames += 1;
    if *ready_frames == 30 {
        commands
            .spawn(bevy::render::view::screenshot::Screenshot::primary_window())
            .observe(finish);
    }
}

fn finish(
    captured: On<bevy::render::view::screenshot::ScreenshotCaptured>,
    mut exit: MessageWriter<AppExit>,
) {
    captured
        .image
        .clone()
        .try_into_dynamic()
        .expect("screenshot image format")
        .to_rgb8()
        .save("target/fairygui-custom-source.png")
        .expect("save custom source screenshot");
    println!(
        "custom source smoke PASSED: exported UI and rendered atlas retain the named asset source"
    );
    exit.write(AppExit::Success);
}
