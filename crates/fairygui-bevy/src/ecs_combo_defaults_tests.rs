use super::*;
use fairygui_core::package::ObjectType;

#[test]
fn global_combo_defaults_apply_before_initialize_and_preserve_existing_edits() {
    let (mut app, first, asset) = fixture(false);
    load(&mut app, &asset);
    #[derive(Resource, Default)]
    struct Seen(Vec<i32>);
    app.init_resource::<Seen>().add_systems(
        Update,
        (|gui: GuiQuery, roots: Query<Entity, Added<GuiRootView>>, mut seen: ResMut<Seen>| {
            for root in &roots {
                seen.0
                    .push(gui.combo_box(root).unwrap().visible_item_count());
            }
        })
        .in_set(GuiSystems::Initialize),
    );
    app.world_mut()
        .resource_mut::<GuiConfig>()
        .combo_box
        .visible_item_count = 4;
    app.update();
    assert_eq!(app.world().resource::<Seen>().0, [4]);
    let first_view = view(&app, first);
    app.world_mut()
        .get_mut::<GuiComboBoxState>(first_view)
        .unwrap()
        .visible_item_count = 6;
    app.world_mut()
        .resource_mut::<GuiConfig>()
        .combo_box
        .visible_item_count = 2;
    let second = app
        .world_mut()
        .spawn(FairyGuiRoot::new(asset.clone(), "ComboBox"))
        .id();
    let plain = app
        .world_mut()
        .spawn(FairyGuiRoot::from_type(ObjectType::ComboBox))
        .id();
    app.update();
    assert_eq!(snapshot(&mut app, first).visible_item_count(), 6);
    assert_eq!(snapshot(&mut app, second).visible_item_count(), 2);
    assert_eq!(snapshot(&mut app, plain).visible_item_count(), 2);
    app.world_mut()
        .resource_mut::<GuiConfig>()
        .combo_box
        .visible_item_count = 9;
    app.update();
    assert_eq!(snapshot(&mut app, first).visible_item_count(), 6);
    assert_eq!(snapshot(&mut app, second).visible_item_count(), 2);
    assert_eq!(snapshot(&mut app, plain).visible_item_count(), 2);
}

#[test]
fn pending_and_async_roots_use_current_defaults_and_allow_owner_overrides() {
    let (mut app, pending, asset) = fixture(false);
    app.world_mut()
        .resource_mut::<GuiConfig>()
        .combo_box
        .visible_item_count = 3;
    app.update();
    assert!(app.world().get::<GuiRootView>(pending).is_none());
    app.world_mut()
        .resource_mut::<GuiConfig>()
        .combo_box
        .visible_item_count = 5;
    load(&mut app, &asset);
    app.update();
    assert_eq!(snapshot(&mut app, pending).visible_item_count(), 5);
    let asynchronous = app
        .world_mut()
        .spawn(FairyGuiRoot::new(asset.clone(), "ComboBox").with_build_budget(1))
        .id();
    let mut requested = GuiComboBoxState::new(vec!["One".into()], vec!["1".into()]);
    requested.visible_item_count = 7;
    let overridden = app
        .world_mut()
        .spawn((
            FairyGuiRoot::new(asset, "ComboBox").with_build_budget(1),
            requested,
        ))
        .id();
    for _ in 0..1000 {
        app.world_mut()
            .resource_mut::<GuiConfig>()
            .combo_box
            .visible_item_count = 8;
        app.update();
        if app.world().get::<GuiRootView>(asynchronous).is_some()
            && app.world().get::<GuiRootView>(overridden).is_some()
        {
            break;
        }
    }
    assert_eq!(snapshot(&mut app, asynchronous).visible_item_count(), 8);
    assert_eq!(snapshot(&mut app, overridden).visible_item_count(), 7);
    assert_eq!(snapshot(&mut app, pending).visible_item_count(), 5);
}

#[test]
fn default_count_limits_popup_height_and_per_control_edits_apply_on_reopen() {
    let (mut app, owner, asset) = fixture(false);
    app.world_mut()
        .resource_mut::<GuiConfig>()
        .combo_box
        .visible_item_count = 2;
    load(&mut app, &asset);
    app.update();
    let entity = view(&app, owner);
    app.world_mut()
        .get_mut::<GuiComboBoxState>(entity)
        .unwrap()
        .items = (0..6).map(|i| format!("Item {i}")).collect();
    app.update();

    fn height(app: &mut App, owner: Entity, count: usize) -> f32 {
        open(app, owner);
        let list = snapshot(app, owner).list().unwrap();
        let rows = app.world().get::<GuiObjectInfo>(list).unwrap().children();
        assert_eq!(
            rows.len(),
            6,
            "remaining rows remain available for scrolling"
        );
        let row = app.world().get::<GuiTransform>(rows[count - 1]).unwrap();
        let runtime = app.world().non_send::<GuiRuntime>();
        let object = app.world().get::<GObjectRef>(list).unwrap().0;
        let fairygui_core::widget::ControlData::List(data) =
            runtime.store().object(object).unwrap().control()
        else {
            panic!("expected list")
        };
        let expected = row.position.y + row.size.y + data.item_margin.bottom;
        let actual = app.world().get::<GuiTransform>(list).unwrap().size.y;
        assert!((actual - expected).abs() < 0.01, "{actual} != {expected}");
        actual
    }
    let two_rows = height(&mut app, owner, 2);
    app.world_mut()
        .run_system_once(|mut popup: crate::GuiPopup| popup.hide_all())
        .unwrap();
    app.world_mut()
        .resource_mut::<GuiConfig>()
        .combo_box
        .visible_item_count = 1;
    app.update();
    assert_eq!(height(&mut app, owner, 2), two_rows);
    app.world_mut()
        .run_system_once(|mut popup: crate::GuiPopup| popup.hide_all())
        .unwrap();
    app.world_mut()
        .get_mut::<GuiComboBoxState>(entity)
        .unwrap()
        .visible_item_count = 3;
    app.update();
    assert!(height(&mut app, owner, 3) > two_rows);
}
