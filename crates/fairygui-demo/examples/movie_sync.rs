//! `cargo run -p fairygui-demo --example movie_sync [-- --smoke]`
//! Space copies native playback phase while each target keeps its own settings.
use bevy::prelude::*;
use fairygui_bevy::prelude::*;

#[derive(Component)]
struct Source;
#[derive(Component)]
struct Following;
#[derive(Component)]
struct Frozen;
#[derive(Component)]
struct Status;
#[derive(Resource, Default)]
struct Run {
    smoke: bool,
    copies: u32,
    synced_at: Option<f32>,
    frozen_frame: i32,
}

fn main() {
    let mut render = bevy::render::settings::WgpuSettings::default();
    if cfg!(target_os = "windows") && std::env::var_os("WGPU_BACKEND").is_none() {
        render.backends = Some(bevy::render::settings::Backends::DX12);
    }
    let smoke = std::env::args().any(|arg| arg == "--smoke");
    let mut app = App::new();
    app.insert_resource(Run { smoke, ..default() })
        .add_plugins((
            DefaultPlugins
                .set(bevy::asset::AssetPlugin {
                    file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/assets").into(),
                    ..default()
                })
                .set(bevy::render::RenderPlugin {
                    render_creation: render.into(),
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "FairyGUI movie synchronization".into(),
                        resolution: (800, 480).into(),
                        ..default()
                    }),
                    ..default()
                }),
            FairyGuiPlugin,
        ))
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (synchronize, update_status)
                .chain()
                .in_set(GuiSystems::PostLayout),
        );
    if smoke {
        app.add_systems(PostUpdate, verify.after(bevy::ui::UiSystems::Layout));
    }
    app.run();
}

fn label(
    commands: &mut Commands,
    panel: Entity,
    text: &str,
    position: Vec2,
    size: Vec2,
    font_size: i32,
) -> Entity {
    commands
        .spawn((
            FairyGuiRoot::from_type(ObjectType::Text)
                .with_parent(panel)
                .with_position(position)
                .with_size(size),
            GuiText::new(text),
            GuiTextFormat {
                font_size,
                color: Color::WHITE,
                ..default()
            },
        ))
        .id()
}

fn setup(mut commands: Commands, server: Res<AssetServer>) {
    commands.spawn(Camera2d);
    let panel = commands
        .spawn(FairyGuiRoot::from_type(ObjectType::Component).with_window_size())
        .id();
    label(
        &mut commands,
        panel,
        "Space: copy native playback phase",
        Vec2::new(32., 24.),
        Vec2::new(730., 40.),
        24,
    );
    let asset: Handle<FuiAsset> = server.load("ui/Bag.fui");
    for (index, title) in ["Source", "Running target", "Paused target"]
        .into_iter()
        .enumerate()
    {
        let x = 72. + index as f32 * 240.;
        label(
            &mut commands,
            panel,
            title,
            Vec2::new(x, 104.),
            Vec2::new(220., 40.),
            20,
        );
        let root = if index == 1 {
            FairyGuiRoot::from_type(ObjectType::Loader)
        } else {
            FairyGuiRoot::new(asset.clone(), "quan")
        };
        let mut movie = commands.spawn(
            root.with_parent(panel)
                .with_position(Vec2::new(x, 164.))
                .with_size(Vec2::splat(160.)),
        );
        if index == 1 {
            movie.insert(GuiIcon::new("ui://Bag/quan"));
        } else {
            movie.insert(GuiAnimationState::new(
                index != 2,
                index as i32 * 2,
                if index == 2 { 2. } else { 1. },
            ));
        }
        match index {
            0 => {
                movie.insert(Source);
            }
            1 => {
                movie.insert(Following);
            }
            _ => {
                movie.insert(Frozen);
            }
        }
    }
    let status = label(
        &mut commands,
        panel,
        "Each movie starts with its own phase",
        Vec2::new(32., 376.),
        Vec2::new(730., 40.),
        20,
    );
    commands.entity(status).insert(Status);
}

fn synchronize(
    keyboard: Res<ButtonInput<KeyCode>>,
    time: Res<Time<bevy::time::Real>>,
    mut run: ResMut<Run>,
    source: Query<Entity, With<Source>>,
    targets: Query<Entity, Or<(With<Following>, With<Frozen>)>>,
    gui: GuiQuery,
    mut movies: GuiAnimations,
) {
    let source = source.single().unwrap();
    let Some(current) = gui
        .animation(source)
        .filter(|state| state.frame_count() > 0)
    else {
        return;
    };
    if targets.iter().any(|target| {
        gui.animation(target)
            .is_none_or(|state| state.frame_count() == 0)
    }) {
        return;
    }
    if !keyboard.just_pressed(KeyCode::Space)
        && !(run.smoke && run.synced_at.is_none() && time.elapsed_secs() >= 1.)
    {
        return;
    }
    run.frozen_frame = current.frame();
    for target in &targets {
        assert!(movies.sync_status(target, source));
    }
    run.copies += 1;
    run.synced_at = Some(time.elapsed_secs());
}

fn update_status(run: Res<Run>, mut labels: Query<&mut GuiText, With<Status>>) {
    if run.copies > 0 && run.is_changed() {
        for mut label in &mut labels {
            label.set(format!(
                "Copied {} time(s); target settings retained",
                run.copies
            ));
        }
    }
}

fn verify(
    time: Res<Time<bevy::time::Real>>,
    run: Res<Run>,
    gui: GuiQuery,
    source: Query<Entity, With<Source>>,
    following: Query<Entity, With<Following>>,
    frozen: Query<Entity, With<Frozen>>,
    mut captured: Local<bool>,
    mut commands: Commands,
) {
    assert!(time.elapsed_secs() < 120., "movie sync smoke timed out");
    let Some(synced_at) = run.synced_at else {
        return;
    };
    let source = gui.animation(source.single().unwrap()).unwrap();
    let following = gui.animation(following.single().unwrap()).unwrap();
    let frozen = gui.animation(frozen.single().unwrap()).unwrap();
    assert_eq!(source.frame(), following.frame());
    assert!(following.is_playing());
    assert!(!frozen.is_playing());
    assert_eq!(frozen.time_scale(), 2.);
    assert_eq!(frozen.frame(), run.frozen_frame);
    if !*captured && time.elapsed_secs() - synced_at >= 1. {
        *captured = true;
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
        .expect("screenshot format")
        .to_rgb8()
        .save("target/fairygui-movie-sync.png")
        .expect("save movie sync screenshot");
    println!(
        "movie sync smoke PASSED: running movies share phase; paused target retains Playing and speed"
    );
    exit.write(AppExit::Success);
}
