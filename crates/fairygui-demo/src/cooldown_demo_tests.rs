use super::*;
use bevy::ecs::system::SystemState;
use fairygui_bevy::FuiAsset;

fn fixture() -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        FairyGuiPlugin,
    ))
    .init_resource::<ButtonInput<MouseButton>>()
    .add_message::<bevy::input::mouse::MouseWheel>()
    .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::ZERO,
    ))
    .add_systems(Update, bind.in_set(GuiSystems::Initialize));
    let handle: Handle<FuiAsset> = app
        .world()
        .resource::<AssetServer>()
        .load("ui/Cooldown.fui");
    let package = fairygui_bevy::core::FuiPackage::parse(
        "Cooldown",
        include_bytes!("../assets/ui/Cooldown.fui"),
    )
    .unwrap();
    app.world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .insert(
            handle.id(),
            FuiAsset {
                package,
                res_key: "ui/Cooldown".into(),
            },
        )
        .unwrap();
    let owner = app
        .world_mut()
        .spawn(FairyGuiRoot::new(handle, Main::ITEM_NAME))
        .id();
    app.update();
    (app, owner)
}
fn values(app: &mut App, owner: Entity) -> [f64; 2] {
    let mut state = SystemState::<GuiQuery>::new(app.world_mut());
    let gui = state.get(app.world()).unwrap();
    let binding = Main::bind(&gui, owner).unwrap();
    [binding.b0.entity(), binding.b1.entity()].map(|entity| gui.progress(entity).unwrap().value())
}
#[test]
fn cooldown_uses_independent_native_quad_out_cycles_and_disposes_them() {
    let (mut app, owner) = fixture();
    assert!(app.world().get::<Cooldown>(owner).is_some());
    assert_eq!(values(&mut app, owner), [0., 10.]);
    assert_eq!(
        app.world().non_send::<GuiRuntime>().store().tween_count(),
        2
    );
    app.world_mut()
        .non_send_mut::<GuiRuntime>()
        .store_mut()
        .advance_tweens(2.5);
    app.update();
    assert_eq!(values(&mut app, owner), [75., 5.625]);
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(
        values(&mut app, owner),
        [75., 5.625],
        "binding must not restart playback"
    );
    app.world_mut()
        .non_send_mut::<GuiRuntime>()
        .store_mut()
        .advance_tweens(2.5);
    app.update();
    assert_eq!(values(&mut app, owner), [0., 2.5]);
    app.world_mut()
        .non_send_mut::<GuiRuntime>()
        .store_mut()
        .advance_tweens(5.);
    app.update();
    assert_eq!(values(&mut app, owner), [0., 10.]);
    app.world_mut().despawn(owner);
    app.update();
    assert_eq!(
        app.world().non_send::<GuiRuntime>().store().tween_count(),
        0
    );
}
