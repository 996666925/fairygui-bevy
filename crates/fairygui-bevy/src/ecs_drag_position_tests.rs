use super::*;
use crate::GuiTransform;

#[test]
fn component_position_edits_survive_automatic_and_explicit_mouse_and_touch_drags() {
    for explicit in [false, true] {
        for touch in [false, true] {
            let (mut app, window, _, control, _) = fixture();
            if explicit {
                app.world_mut().entity_mut(control).remove::<GuiDraggable>();
            }
            if touch {
                app.init_resource::<HoverMap>();
                app.world_mut().resource_mut::<HoverMap>().insert(
                    PointerId::Touch(71),
                    [(
                        control,
                        HitData::new(Entity::PLACEHOLDER, 0., Some(Vec3::ZERO), None),
                    )]
                    .into_iter()
                    .collect(),
                );
                send_touch(&mut app, window, 71, TouchPhase::Started, Vec2::splat(10.));
            } else {
                mouse(&mut app, true);
            }
            if explicit {
                assert!(start(&mut app, control, touch.then_some(71)));
            }
            if touch {
                send_touch(&mut app, window, 71, TouchPhase::Moved, Vec2::splat(40.));
            } else {
                move_mouse(&mut app, window, Vec2::splat(40.));
            }
            assert!(
                app.world()
                    .get::<GuiObjectDragState>(control)
                    .unwrap()
                    .is_dragging()
            );
            let edited = at(&app, control) + Vec2::new(100., 200.);
            app.world_mut()
                .get_mut::<GuiTransform>(control)
                .unwrap()
                .position = edited;
            app.update();
            assert_eq!(at(&app, control), edited);
            for coordinate in [50., 60.] {
                if touch {
                    send_touch(
                        &mut app,
                        window,
                        71,
                        TouchPhase::Moved,
                        Vec2::splat(coordinate),
                    );
                } else {
                    move_mouse(&mut app, window, Vec2::splat(coordinate));
                }
                let delta = coordinate - if explicit { 10. } else { 40. };
                assert_eq!(
                    at(&app, control),
                    edited + Vec2::splat(delta),
                    "explicit={explicit}, touch={touch}, coordinate={coordinate}"
                );
            }
            if touch {
                send_touch(&mut app, window, 71, TouchPhase::Ended, Vec2::splat(60.));
            } else {
                mouse(&mut app, false);
            }
            assert_eq!(
                app.world()
                    .resource::<Events>()
                    .0
                    .iter()
                    .filter(|(kind, _)| *kind == EventKind::DragEnd)
                    .count(),
                1
            );
        }
    }
}

#[test]
fn drag_move_observer_position_edit_updates_the_next_movement_origin() {
    let (mut app, window, _, control, _) = fixture();
    assert!(start(&mut app, control, None));
    let origin = at(&app, control);
    app.world_mut().entity_mut(control).observe(
        move |_: On<GuiDragMove>,
              mut transforms: Query<&mut GuiTransform>,
              mut once: Local<bool>| {
            if !*once {
                transforms.get_mut(control).unwrap().position += Vec2::new(100., 200.);
                *once = true;
            }
        },
    );
    move_mouse(&mut app, window, Vec2::splat(20.));
    assert_eq!(at(&app, control), origin + Vec2::new(110., 210.));
    move_mouse(&mut app, window, Vec2::splat(30.));
    assert_eq!(at(&app, control), origin + Vec2::new(130., 230.));
    move_mouse(&mut app, window, Vec2::splat(40.));
    assert_eq!(at(&app, control), origin + Vec2::new(140., 240.));
}
