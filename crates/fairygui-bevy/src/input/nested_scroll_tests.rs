use super::*;
use crate::GuiWorldExt as _;
use crate::{FairyGuiPlugin, FuiAsset, GuiInput, GuiQuery, GuiTouchBegin, GuiView, GuiVirtualList};
use bevy::ecs::system::SystemState;
use bevy::window::PrimaryWindow;

fn cancel(app: &mut App, entity: Entity) {
    let mut state = SystemState::<GuiInput>::new(app.world_mut());
    assert!(
        state
            .get_mut(app.world_mut())
            .unwrap()
            .cancel_scroll_drag(entity)
    );
}

fn fixture() -> (App, Entity, Entity, Vec<Entity>) {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        FairyGuiPlugin,
    ))
    .init_resource::<ButtonInput<MouseButton>>()
    .add_message::<MouseWheel>()
    .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_millis(16),
    ));
    let package = fairygui_core::FuiPackage::parse(
        "ScrollPane",
        include_bytes!("../../../fairygui-demo/assets/ui/ScrollPane.fui"),
    )
    .unwrap();
    let asset = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .add(FuiAsset {
            package,
            res_key: "ui/ScrollPane".into(),
        });
    let owner = app
        .world_mut()
        .spawn(GuiView::from_package(asset, "Main"))
        .id();
    let mut window = Window {
        focused: true,
        ..default()
    };
    window.set_cursor_position(Some(Vec2::splat(200.)));
    let window = app.world_mut().spawn((window, PrimaryWindow)).id();
    app.update();
    let mut query = SystemState::<GuiQuery>::new(app.world_mut());
    let list = query
        .get(app.world())
        .unwrap()
        .child_by_name(owner, "list")
        .unwrap();
    let width = app
        .world()
        .get::<crate::GuiScrollState>(list)
        .unwrap()
        .view_size()
        .x;
    app.world_mut()
        .entity_mut(list)
        .insert(GuiVirtualList::new(1000, move |index, row| {
            row.set_size(Vec2::new(width, row.size().y));
            row.set_text(&format!("Item {index}"));
            row.set_scroll_position(Vec2::ZERO);
        }));
    app.update();
    let rows = app
        .world()
        .get::<crate::GuiListState>(list)
        .unwrap()
        .items()
        .to_vec();
    assert!(rows.len() > 2);
    (app, window, list, rows)
}
fn hover(app: &mut App, target: Entity) {
    let mut query = app.world_mut().query_filtered::<Entity, With<Hovered>>();
    let entities: Vec<_> = query.iter(app.world()).collect();
    for entity in entities {
        app.world_mut()
            .entity_mut(entity)
            .insert(Hovered(entity == target));
    }
    app.world_mut().entity_mut(target).insert((
        ComputedStackIndex(999),
        RelativeCursorPosition {
            cursor_over: true,
            normalized: Some(Vec2::ZERO),
        },
    ));
}
fn press(app: &mut App, row: Entity) {
    hover(app, row);
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .clear();
}
fn move_to(app: &mut App, window: Entity, position: Vec2) {
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(position));
    app.update();
}

#[test]
fn additional_touch_windows_route_independently_from_the_selected_mouse_window() {
    use bevy::input::touch::{TouchInput, TouchPhase};
    use bevy::picking::{backend::HitData, hover::HoverMap};

    #[derive(Resource, Default)]
    struct TouchStarts(Vec<(u64, Entity)>);
    fn started(event: On<GuiTouchBegin>, mut seen: ResMut<TouchStarts>) {
        seen.0
            .push((event.event().event.touch_id.unwrap(), event.entity));
    }

    let (mut app, primary_window, _list, rows) = fixture();
    let mut secondary_window = Window {
        focused: true,
        ..default()
    };
    secondary_window.set_cursor_position(Some(Vec2::splat(200.)));
    let secondary = app.world_mut().spawn(secondary_window).id();
    app.init_resource::<TouchStarts>()
        .init_resource::<HoverMap>();
    app.world_mut().entity_mut(rows[0]).observe(started);
    app.world_mut().resource_mut::<HoverMap>().insert(
        PointerId::Touch(71),
        [(
            rows[0],
            HitData::new(Entity::PLACEHOLDER, 0., Some(Vec3::ZERO), None),
        )]
        .into(),
    );
    app.world_mut().write_message(TouchInput {
        id: 71,
        window: secondary,
        phase: TouchPhase::Started,
        position: Vec2::splat(200.),
        force: None,
    });
    app.update();
    assert!(app.world().resource::<TouchStarts>().0.is_empty());

    app.world_mut().resource_mut::<HoverMap>().insert(
        PointerId::Touch(73),
        [(
            rows[0],
            HitData::new(Entity::PLACEHOLDER, 0., Some(Vec3::ZERO), None),
        )]
        .into(),
    );
    app.world_mut().write_message(TouchInput {
        id: 73,
        window: primary_window,
        phase: TouchPhase::Started,
        position: Vec2::splat(200.),
        force: None,
    });
    app.update();
    assert_eq!(app.world().resource::<TouchStarts>().0, [(73, rows[0])]);

    app.world_mut()
        .resource_mut::<GuiInputSettings>()
        .additional_touch_windows
        .push(secondary);
    app.world_mut().resource_mut::<HoverMap>().insert(
        PointerId::Touch(72),
        [(
            rows[0],
            HitData::new(Entity::PLACEHOLDER, 0., Some(Vec3::ZERO), None),
        )]
        .into(),
    );
    app.world_mut().write_message(TouchInput {
        id: 72,
        window: secondary,
        phase: TouchPhase::Started,
        position: Vec2::splat(200.),
        force: None,
    });
    app.update();
    assert_eq!(
        app.world().resource::<TouchStarts>().0,
        [(73, rows[0]), (72, rows[0])]
    );
    let captures = app.world().resource::<GuiInputState>().captures();
    assert_eq!(
        captures
            .iter()
            .filter_map(|capture| match capture.pointer() {
                GuiPointerId::Touch(id) => Some((id, capture.window())),
                GuiPointerId::Mouse(_) => None,
            })
            .collect::<Vec<_>>(),
        [(72, secondary), (73, primary_window)]
    );
    app.world_mut()
        .resource_mut::<GuiInputSettings>()
        .additional_touch_windows
        .clear();
    app.update();
    let captures = app.world().resource::<GuiInputState>().captures();
    assert_eq!(
        captures
            .iter()
            .find(|capture| capture.pointer() == GuiPointerId::Touch(72)),
        None
    );
    assert_eq!(
        captures
            .iter()
            .find(|capture| capture.pointer() == GuiPointerId::Touch(73))
            .map(GuiPointerCapture::window),
        Some(primary_window)
    );
}

fn offset(app: &App, entity: Entity) -> Vec2 {
    app.world()
        .get::<crate::GuiScrollState>(entity)
        .unwrap()
        .display_position()
}

#[test]
fn pending_nested_cancellation_does_not_restart_and_two_fingers_choose_independent_panes() {
    use bevy::input::touch::{TouchInput, TouchPhase};
    use bevy::picking::{backend::HitData, hover::HoverMap};
    let (mut app, window, list, rows) = fixture();
    press(&mut app, rows[0]);
    cancel(&mut app, rows[0]);
    cancel(&mut app, list);
    app.update();
    move_to(&mut app, window, Vec2::new(80., 80.));
    assert_eq!(offset(&app, rows[0]), Vec2::ZERO);
    assert_eq!(offset(&app, list), Vec2::ZERO);
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .release(MouseButton::Left);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .clear();
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(None);
    app.init_resource::<HoverMap>();
    for (id, row) in [(11, rows[0]), (22, rows[1]), (33, rows[2])] {
        app.world_mut().resource_mut::<HoverMap>().insert(
            PointerId::Touch(id),
            [(
                row,
                HitData::new(Entity::PLACEHOLDER, 0., Some(Vec3::ZERO), None),
            )]
            .into(),
        );
        app.world_mut().write_message(TouchInput {
            id,
            window,
            phase: TouchPhase::Started,
            position: Vec2::splat(200.),
            force: None,
        });
    }
    app.update();
    for (id, position) in [(11, Vec2::new(120., 198.)), (22, Vec2::new(198., 120.))] {
        app.world_mut().write_message(TouchInput {
            id,
            window,
            phase: TouchPhase::Moved,
            position,
            force: None,
        });
        app.update();
    }
    assert!((offset(&app, rows[0]).x - 80.).abs() < 0.01);
    assert!((offset(&app, list).y - 80.).abs() < 0.01);
    assert_eq!(offset(&app, rows[1]), Vec2::ZERO);
    // A third finger cannot steal the already owned outer pane.
    app.world_mut().write_message(TouchInput {
        id: 33,
        window,
        phase: TouchPhase::Moved,
        position: Vec2::new(198., 60.),
        force: None,
    });
    app.update();
    assert!((offset(&app, list).y - 80.).abs() < 0.01);
    cancel(&mut app, rows[0]);
    app.update();
    app.world_mut().write_message(TouchInput {
        id: 11,
        window,
        phase: TouchPhase::Moved,
        position: Vec2::new(40., 198.),
        force: None,
    });
    app.update();
    assert!((offset(&app, rows[0]).x - 80.).abs() < 0.01);
    assert!(
        app.world()
            .get::<crate::GuiScrollState>(list)
            .unwrap()
            .is_dragging()
    );
}

#[test]
fn nested_scroll_axes_choose_the_inner_horizontal_or_outer_vertical_and_lock_the_winner() {
    for (delta, horizontal) in [(Vec2::new(-80., -4.), true), (Vec2::new(-4., -80.), false)] {
        let (mut app, window, list, rows) = fixture();
        press(&mut app, rows[0]);
        move_to(&mut app, window, Vec2::splat(200.) + delta);
        if horizontal {
            assert_eq!(offset(&app, list), Vec2::ZERO);
            assert!((offset(&app, rows[0]).x - 80.).abs() < 0.01);
            assert!(
                app.world()
                    .get::<crate::GuiScrollState>(rows[0])
                    .unwrap()
                    .is_dragging()
            );
            move_to(
                &mut app,
                window,
                Vec2::splat(200.) + delta + Vec2::new(0., -90.),
            );
            assert_eq!(
                offset(&app, list),
                Vec2::ZERO,
                "axis ownership cannot switch mid-drag"
            );
        } else {
            assert!((offset(&app, list).y - 80.).abs() < 0.01);
            assert_eq!(offset(&app, rows[0]), Vec2::ZERO);
            assert!(
                app.world()
                    .get::<crate::GuiScrollState>(list)
                    .unwrap()
                    .is_dragging()
            );
        }
    }
}

#[test]
fn mouse_scroll_sensitivity_is_independent_from_application_drag_threshold() {
    for (sensitivity, before, at) in [(20., 19., 20.), (8., 7., 8.)] {
        let (mut app, window, list, rows) = fixture();
        {
            let mut settings = app.world_mut().resource_mut::<GuiInputSettings>();
            settings.drag_threshold = 32.;
            settings.scroll_sensitivity = sensitivity;
        }
        press(&mut app, rows[0]);

        move_to(&mut app, window, Vec2::new(200., 200. - before));
        assert_eq!(offset(&app, list), Vec2::ZERO);
        assert!(
            !app.world()
                .resource::<GuiInputState>()
                .capture(GuiPointerId::Mouse(MouseButton::Left))
                .unwrap()
                .suppresses_click(),
            "movement below configured drag threshold should remain eligible for click"
        );

        move_to(&mut app, window, Vec2::new(200., 200. - at));
        assert!((offset(&app, list).y - at).abs() < 0.01);
        assert!(
            app.world()
                .resource::<GuiInputState>()
                .capture(GuiPointerId::Mouse(MouseButton::Left))
                .unwrap()
                .suppresses_click(),
            "claiming the scroll gesture must cancel the click even below drag_threshold"
        );
    }
}

#[test]
fn touch_scroll_starts_at_native_sensitivity_even_when_drag_threshold_is_higher() {
    use bevy::input::touch::{TouchInput, TouchPhase};
    use bevy::picking::{backend::HitData, hover::HoverMap};

    let (mut app, window, list, rows) = fixture();
    app.world_mut()
        .resource_mut::<GuiInputSettings>()
        .drag_threshold = 32.;
    app.init_resource::<HoverMap>();
    app.world_mut().resource_mut::<HoverMap>().insert(
        PointerId::Touch(81),
        [(
            rows[0],
            HitData::new(Entity::PLACEHOLDER, 0., Some(Vec3::ZERO), None),
        )]
        .into(),
    );
    app.world_mut().write_message(TouchInput {
        id: 81,
        window,
        phase: TouchPhase::Started,
        position: Vec2::splat(200.),
        force: None,
    });
    app.update();

    for (distance, expected) in [(19., 0.), (20., 20.)] {
        app.world_mut().write_message(TouchInput {
            id: 81,
            window,
            phase: TouchPhase::Moved,
            position: Vec2::new(200., 200. - distance),
            force: None,
        });
        app.update();
        assert!((offset(&app, list).y - expected).abs() < 0.01);
        assert_eq!(
            app.world()
                .resource::<GuiInputState>()
                .capture(GuiPointerId::Touch(81))
                .unwrap()
                .suppresses_click(),
            expected > 0.
        );
    }
}

#[test]
fn zero_scroll_sensitivity_does_not_claim_a_stationary_touch() {
    use bevy::input::touch::{TouchInput, TouchPhase};
    use bevy::picking::{backend::HitData, hover::HoverMap};

    let (mut app, window, list, rows) = fixture();
    app.world_mut()
        .resource_mut::<GuiInputSettings>()
        .scroll_sensitivity = 0.;
    app.init_resource::<HoverMap>();
    app.world_mut().resource_mut::<HoverMap>().insert(
        PointerId::Touch(82),
        [(
            rows[0],
            HitData::new(Entity::PLACEHOLDER, 0., Some(Vec3::ZERO), None),
        )]
        .into(),
    );
    app.world_mut().write_message(TouchInput {
        id: 82,
        window,
        phase: TouchPhase::Started,
        position: Vec2::splat(200.),
        force: None,
    });
    app.update();
    app.update();

    assert!(
        !app.world()
            .get::<crate::GuiScrollState>(list)
            .unwrap()
            .is_dragging()
    );
    assert!(
        !app.world()
            .resource::<GuiInputState>()
            .capture(GuiPointerId::Touch(82))
            .unwrap()
            .suppresses_click()
    );
}

#[test]
fn direct_scroll_cancel_keeps_animation_and_prevents_capture_restart_or_release_inertia() {
    let (mut app, window, list, rows) = fixture();
    press(&mut app, rows[0]);
    move_to(&mut app, window, Vec2::new(120., 200.));
    assert!(offset(&app, rows[0]).x > 70.);
    cancel(&mut app, rows[0]);
    if let Some(mut object) = app.world_mut().gui_mut(rows[0]) {
        object.scroll_to(Vec2::ZERO, true)
    }
    app.update();
    assert!(
        !app.world()
            .get::<crate::GuiScrollState>(rows[0])
            .unwrap()
            .is_dragging()
    );
    assert!(
        app.world()
            .get::<crate::GuiScrollState>(rows[0])
            .unwrap()
            .is_animating()
    );
    move_to(&mut app, window, Vec2::new(20., 100.));
    for _ in 0..40 {
        app.update();
    }
    assert_eq!(offset(&app, rows[0]), Vec2::ZERO);
    assert_eq!(offset(&app, list), Vec2::ZERO);
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .release(MouseButton::Left);
    app.update();
    assert!(
        !app.world()
            .get::<crate::GuiScrollState>(rows[0])
            .unwrap()
            .is_animating()
    );
    assert!(
        app.world_mut()
            .non_send_mut::<GuiRuntime>()
            .store_mut()
            .drain_pull_releases()
            .is_empty()
    );
}
