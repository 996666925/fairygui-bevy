use crate::prelude::*;
use bevy::prelude::*;

#[derive(Component)]
struct Panel;
#[derive(Component)]
struct Bound;
#[derive(Resource, Default)]
struct Seen {
    spawned: bool,
    initialized: usize,
    events: usize,
    updates: usize,
    layout: usize,
    synced: usize,
}

fn fixture() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        FairyGuiPlugin,
    ))
    .init_resource::<ButtonInput<MouseButton>>()
    .add_message::<bevy::input::mouse::MouseWheel>()
    .init_resource::<Seen>();
    app
}

fn spawn_in_update(mut commands: Commands, mut seen: ResMut<Seen>) {
    if !seen.spawned {
        commands.spawn((
            Panel,
            FairyGuiRoot::from_type(ObjectType::Text).with_size(Vec2::new(100., 40.)),
        ));
        seen.spawned = true;
    }
}
fn initialize(
    mut commands: Commands,
    roots: Query<(Entity, &GuiRootView), (With<Panel>, Added<GuiRootView>)>,
    mut seen: ResMut<Seen>,
) {
    for (owner, view) in &roots {
        commands.entity(owner).insert(Bound);
        commands.entity(view.0).insert(GuiText::new("ready"));
        seen.initialized += 1;
    }
}
fn after_layout(
    roots: Query<&GuiRootView, (With<Panel>, With<Bound>)>,
    mut text: Query<&mut GuiText>,
    mut seen: ResMut<Seen>,
) {
    for view in &roots {
        let mut text = text.get_mut(view.0).unwrap();
        if seen.layout == 0 {
            assert_eq!(text.value(), "ready");
        }
        *text = GuiText::new("projected");
        seen.layout += 1;
    }
}
fn after_sync(roots: Query<&GuiRootView, With<Panel>>, gui: GuiQuery, mut seen: ResMut<Seen>) {
    for view in &roots {
        assert_eq!(gui.text(view.0).unwrap(), "projected");
        seen.synced += 1;
    }
}

#[test]
fn update_commands_and_initialization_reach_the_first_projection() {
    let mut app = fixture();
    app.add_systems(Update, spawn_in_update)
        .add_systems(GuiSchedule::Initialize, initialize)
        .add_systems(GuiSchedule::AfterLayout, after_layout)
        .add_systems(GuiSchedule::AfterSync, after_sync);
    app.update();
    let seen = app.world().resource::<Seen>();
    assert_eq!((seen.initialized, seen.layout, seen.synced), (1, 1, 1));
    app.update();
    let seen = app.world().resource::<Seen>();
    assert_eq!(seen.initialized, 1, "Added<GuiRootView> must not repeat");
}

#[test]
fn ordinary_update_edits_and_despawns_are_synchronized_in_the_same_frame() {
    fn edit(
        mut commands: Commands,
        roots: Query<(Entity, &GuiRootView), With<Panel>>,
        mut seen: ResMut<Seen>,
    ) {
        for (owner, view) in &roots {
            if seen.updates == 0 {
                commands
                    .entity(view.0)
                    .insert(GuiText::new("changed in Update"));
            } else {
                commands.entity(owner).despawn();
            }
            seen.updates += 1;
        }
    }
    let mut app = fixture();
    let owner = app
        .world_mut()
        .spawn((Panel, FairyGuiRoot::from_type(ObjectType::Text)))
        .id();
    app.update();
    let view = app.world().get::<GuiRootView>(owner).unwrap().0;
    app.add_systems(Update, edit);
    app.update();
    assert_eq!(
        app.world().get::<GuiText>(view).unwrap().value(),
        "changed in Update"
    );
    assert_eq!(
        app.world().get::<Text>(view).unwrap().0,
        "changed in Update"
    );
    app.update();
    assert!(app.world().get_entity(view).is_err());
}

#[test]
fn queued_events_reach_observers_before_update_and_project_their_edits() {
    fn dispatch(roots: Query<&GuiRootView, With<Panel>>, mut gui: GuiMut) {
        for view in &roots {
            assert!(gui.dispatch_custom(view.0, "before_update", GuiEventData::None));
        }
    }
    fn update(roots: Query<&GuiRootView, With<Panel>>, mut seen: ResMut<Seen>) {
        if !roots.is_empty() {
            assert_eq!(seen.events, seen.updates + 1);
            seen.updates += 1;
        }
    }
    let mut app = fixture();
    let owner = app
        .world_mut()
        .spawn((Panel, FairyGuiRoot::from_type(ObjectType::Text)))
        .id();
    app.update();
    let view = app.world().get::<GuiRootView>(owner).unwrap().0;
    app.world_mut().entity_mut(view).observe(
        |event: On<GuiCustomEvent>, mut commands: Commands, mut seen: ResMut<Seen>| {
            seen.events += 1;
            commands
                .entity(event.entity)
                .insert(GuiText::new("clicked"));
        },
    );
    app.add_systems(GuiSchedule::BeforeInput, dispatch)
        .add_systems(Update, update);
    for _ in 0..2 {
        app.update();
        assert_eq!(app.world().get::<Text>(view).unwrap().0, "clicked");
    }
    assert_eq!(app.world().resource::<Seen>().events, 2);
}
