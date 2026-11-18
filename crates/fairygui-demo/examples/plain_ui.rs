//! Run with `cargo run -p fairygui-demo --example plain_ui`.
//! This UI uses native controls and ECS properties without any `.fui` files.
use bevy::prelude::*;
use fairygui_bevy::prelude::*;

#[derive(Component)]
struct Counter;
#[derive(Component)]
struct IncrementButton;
#[derive(Resource, Default)]
struct Clicks(u32);

fn main() {
    let mut render = bevy::render::settings::WgpuSettings::default();
    if cfg!(target_os = "windows") && std::env::var_os("WGPU_BACKEND").is_none() {
        render.backends = Some(bevy::render::settings::Backends::DX12);
    }
    let mut app = App::new();
    app.add_plugins((
        DefaultPlugins
            .set(bevy::render::RenderPlugin {
                render_creation: render.into(),
                ..default()
            })
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "FairyGUI native ECS controls".into(),
                    resolution: (800, 480).into(),
                    ..default()
                }),
                ..default()
            }),
        FairyGuiPlugin,
    ))
    .init_resource::<Clicks>()
    .add_systems(Startup, setup)
    .add_systems(Update, bind.in_set(GuiSystems::Initialize));
    if std::env::args().any(|arg| arg == "--smoke") {
        app.add_systems(PostUpdate, smoke.after(bevy::ui::UiSystems::Layout));
    }
    app.run();
}

fn setup(mut commands: Commands) {
    commands.spawn(Camera2d);
    let panel = commands
        .spawn((
            FairyGuiRoot::from_type(ObjectType::Component).with_window_size(),
            GuiName::new("panel"),
        ))
        .id();
    commands.spawn((
        FairyGuiRoot::from_type(ObjectType::Text)
            .with_parent(panel)
            .with_position(Vec2::new(36., 36.))
            .with_size(Vec2::new(700., 48.)),
        GuiText::new("FairyGUI controls created through ECS"),
        GuiTextFormat {
            font_size: 28,
            color: Color::WHITE,
            ..default()
        },
    ));
    let button = commands
        .spawn((
            FairyGuiRoot::from_type(ObjectType::Button)
                .with_parent(panel)
                .with_position(Vec2::new(36., 120.))
                .with_size(Vec2::new(230., 64.)),
            IncrementButton,
            GuiName::new("increment"),
        ))
        .id();
    commands.spawn((
        FairyGuiRoot::from_type(ObjectType::Graph)
            .with_parent(button)
            .with_size(Vec2::new(230., 64.)),
        GuiGraph {
            kind: GraphType::Rect,
            fill_color: Color::srgb(0.12, 0.42, 0.75),
            corner_radius: Some([8.; 4]),
            ..default()
        },
    ));
    commands.spawn((
        FairyGuiRoot::from_type(ObjectType::Text)
            .with_parent(button)
            .with_size(Vec2::new(230., 64.)),
        GuiText::new("Click to increment"),
        GuiName::new("title"),
        GuiSortingOrder(1),
        GuiTextFormat {
            font_size: 22,
            color: Color::WHITE,
            align: 1,
            vertical_align: 1,
            ..default()
        },
    ));
    commands.spawn((
        FairyGuiRoot::from_type(ObjectType::Text)
            .with_parent(panel)
            .with_position(Vec2::new(36., 220.))
            .with_size(Vec2::new(300., 48.)),
        GuiText::new("Clicks: 0"),
        GuiTextFormat {
            font_size: 24,
            color: Color::WHITE,
            ..default()
        },
        Counter,
        GuiName::new("counter"),
    ));
}

fn bind(
    mut commands: Commands,
    buttons: Query<&GuiRootView, (With<IncrementButton>, Added<GuiRootView>)>,
) {
    for view in &buttons {
        commands.entity(view.0).observe(increment);
    }
}

fn increment(
    _event: On<GuiClick>,
    mut clicks: ResMut<Clicks>,
    mut labels: Query<&mut GuiText, With<Counter>>,
) {
    clicks.0 += 1;
    for mut label in &mut labels {
        label.set(format!("Clicks: {}", clicks.0));
    }
}

fn smoke(
    mut frame: Local<u32>,
    time: Res<Time<bevy::time::Real>>,
    assets: Res<Assets<FuiAsset>>,
    mut ui: ParamSet<(
        GuiQuery,
        Query<&mut GuiText, With<Counter>>,
        Query<&mut GuiName, With<Counter>>,
    )>,
    owners: Query<(Entity, &FairyGuiRoot)>,
    buttons: Query<&GuiRootView, With<IncrementButton>>,
    references: Query<&GObjectRef>,
    nodes: Query<&ComputedNode>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    *frame += 1;
    assert!(
        time.elapsed_secs() < 120.,
        "plain UI did not finish rendering"
    );
    if *frame == 20 {
        assert!(
            assets.is_empty(),
            "native controls must not fabricate package assets"
        );
        let gui = ui.p0();
        for (owner, _) in &owners {
            let view = gui.view(owner).expect("every native owner materialized");
            assert!(gui.get(view).unwrap().package_id().is_none());
            assert!(nodes.get(view).unwrap().size().max_element() > 0.);
        }
        let panel = owners
            .iter()
            .find(|(owner, _)| gui.name(*owner) == Some("panel"))
            .unwrap()
            .0;
        let title = gui
            .child_by_path(panel, "increment/title")
            .expect("named native hierarchy");
        assert_eq!(gui.text(title), Some("Click to increment"));
        assert!(gui.child_by_name(panel, "counter").is_some());
        let button = buttons.single().unwrap().0;
        commands.trigger(GuiClick::new(button, references.get(button).unwrap().0));
    }
    if *frame == 24 {
        for mut label in &mut ui.p1() {
            assert_eq!(
                label.value(),
                "Clicks: 1",
                "typed click observer updates the counter"
            );
            label.set("ECS update applied");
        }
        for mut name in &mut ui.p2() {
            name.set("renamed counter");
        }
    }
    if *frame == 28 {
        let gui = ui.p0();
        assert!(
            owners
                .iter()
                .any(|(owner, _)| gui.text(owner) == Some("ECS update applied"))
        );
        let panel = owners
            .iter()
            .find(|(owner, _)| gui.name(*owner) == Some("panel"))
            .unwrap()
            .0;
        assert!(gui.child_by_name(panel, "counter").is_none());
        let counter = gui
            .child_by_name(panel, "renamed counter")
            .expect("runtime name edit");
        assert_eq!(gui.text(counter), Some("ECS update applied"));
        commands
            .spawn(bevy::render::view::screenshot::Screenshot::primary_window())
            .observe(bevy::render::view::screenshot::save_to_disk(
                "target/fairygui-native-controls.png",
            ));
    }
    if *frame == 32 {
        println!(
            "plain UI smoke PASSED: native controls, nesting, name lookup and rename, first view, text mutation, zero package assets"
        );
        exit.write(AppExit::Success);
    }
}
