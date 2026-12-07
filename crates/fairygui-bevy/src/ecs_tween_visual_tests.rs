use super::*;
use crate::core::{
    Point,
    package::ObjectType,
    transition::{GPath, PathPoint},
};
use crate::{FairyGuiPlugin, FairyGuiRoot, GuiColor, GuiQuery, GuiRootView, GuiWorldExt};
use bevy::ecs::system::SystemState;

fn fixture(kind: ObjectType) -> (App, Entity, Entity) {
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
    ));
    let owner = app.world_mut().spawn(FairyGuiRoot::from_type(kind)).id();
    app.update();
    let view = app.world().get::<GuiRootView>(owner).unwrap().0;
    (app, owner, view)
}
fn advance(app: &mut App, dt: f32) {
    app.world_mut()
        .non_send_mut::<crate::GuiRuntime>()
        .store_mut()
        .advance_tweens(dt);
    app.update();
}
fn position(app: &App, view: Entity) -> Vec2 {
    app.world()
        .get::<crate::GuiTransform>(view)
        .unwrap()
        .position()
}
#[test]
fn path_is_absolute_and_shares_xy_playback_without_affecting_color() {
    let (mut app, owner, view) = fixture(ObjectType::Image);
    let path = GPath::new(&[
        PathPoint::bezier(10., 20., Point::new(60., 120.)),
        PathPoint::straight(110., 20.),
    ]);
    app.world_mut()
        .gui_mut(owner)
        .unwrap()
        .set_position(Vec2::new(300., 400.));
    assert!(app.world_mut().gui_mut(owner).unwrap().tween_with_options(
        GuiTweenTarget::Path(path),
        GuiTweenOptions {
            duration: 2.,
            delay: 0.5,
            ease: 0,
            repeat: 1,
            yoyo: true,
            ..default()
        }
    ));
    app.world_mut().gui_mut(owner).unwrap().tween(
        GuiTweenTarget::Color(Color::srgb(1., 0., 0.)),
        4.,
        0,
    );
    advance(&mut app, 0.25);
    assert_eq!(position(&app, view), Vec2::new(300., 400.));
    advance(&mut app, 1.25);
    assert_eq!(position(&app, view), Vec2::new(60., 70.));
    {
        let mut object = app.world_mut().gui_mut(owner).unwrap();
        let mut tween = object.tween_mut(GuiTweenProperty::Xy).unwrap();
        tween.set_paused(true);
        tween.seek(3.5);
    }
    app.update();
    assert_eq!(position(&app, view), Vec2::new(60., 70.));
    {
        let mut object = app.world_mut().gui_mut(owner).unwrap();
        object.tween_mut(GuiTweenProperty::Xy).unwrap().finish();
    }
    app.update();
    assert_eq!(position(&app, view), Vec2::new(10., 20.));
    let mut state = SystemState::<GuiQuery>::new(app.world_mut());
    let gui = state.get(app.world()).unwrap();
    assert!(gui.tween(owner, GuiTweenProperty::Xy).is_none());
    assert!(gui.tween(owner, GuiTweenProperty::Color).is_some());
    app.world_mut().gui_mut(owner).unwrap().tween_with_options(
        GuiTweenTarget::Path(GPath::new(&[
            PathPoint::straight(5., 6.),
            PathPoint::straight(15., 16.),
        ])),
        GuiTweenOptions {
            duration: 1.,
            ..default()
        },
    );
    app.world_mut().gui_mut(owner).unwrap().tween(
        GuiTweenTarget::Position(Vec2::new(30., 40.)),
        1.,
        0,
    );
    advance(&mut app, 1.);
    assert_eq!(position(&app, view), Vec2::new(30., 40.));
}
#[test]
fn color_interpolates_byte_channels_and_text_aliases_with_independent_opacity() {
    for kind in [ObjectType::Image, ObjectType::Text] {
        let (mut app, owner, view) = fixture(kind);
        app.world_mut()
            .gui_mut(owner)
            .unwrap()
            .set_color(Color::srgba(1., 0., 0., 1.));
        app.world_mut().gui_mut(owner).unwrap().set_alpha(0.5);
        app.world_mut().gui_mut(owner).unwrap().tween(
            GuiTweenTarget::Color(Color::srgba(0., 0., 1., 0.)),
            2.,
            0,
        );
        advance(&mut app, 1.);
        let color = app.world().get::<GuiColor>(view).unwrap().0.to_srgba();
        assert_eq!(
            color,
            bevy::color::Srgba::new(127. / 255., 0., 127. / 255., 127. / 255.)
        );
        assert_eq!(
            app.world().get::<crate::GuiDisplay>(view).unwrap().alpha(),
            0.5
        );
        if kind == ObjectType::Text {
            assert_eq!(
                app.world()
                    .get::<crate::GuiTextFormat>(view)
                    .unwrap()
                    .color
                    .to_srgba(),
                color
            );
        }
        advance(&mut app, 1.);
        assert_eq!(
            app.world().get::<GuiColor>(view).unwrap().0.to_srgba(),
            bevy::color::Srgba::new(0., 0., 1., 0.)
        );
    }
}
#[test]
fn invalid_path_or_color_preserves_playback_and_empty_path_uses_native_origin() {
    let (mut app, owner, view) = fixture(ObjectType::Image);
    app.world_mut().gui_mut(owner).unwrap().tween(
        GuiTweenTarget::Position(Vec2::splat(10.)),
        1.,
        0,
    );
    for points in [
        vec![
            PathPoint::straight(f32::NAN, 0.),
            PathPoint::straight(10., 0.),
        ],
        vec![
            PathPoint::bezier(0., 0., Point::new(f32::INFINITY, 0.)),
            PathPoint::straight(10., 0.),
        ],
    ] {
        assert!(!app.world_mut().gui_mut(owner).unwrap().tween_with_options(
            GuiTweenTarget::Path(GPath::new(&points)),
            GuiTweenOptions::default()
        ));
    }
    assert!(!app.world_mut().gui_mut(owner).unwrap().tween_with_options(
        GuiTweenTarget::Color(Color::srgba(f32::NAN, 0., 0., 1.)),
        GuiTweenOptions::default()
    ));
    advance(&mut app, 0.5);
    assert_eq!(position(&app, view), Vec2::splat(5.));
    app.world_mut()
        .gui_mut(owner)
        .unwrap()
        .tween(GuiTweenTarget::Path(GPath::default()), 0., 0);
    app.update();
    assert_eq!(position(&app, view), Vec2::ZERO);
    let panel = app
        .world_mut()
        .spawn(FairyGuiRoot::from_type(ObjectType::Component))
        .id();
    app.update();
    assert!(!app.world_mut().gui_mut(panel).unwrap().tween_with_options(
        GuiTweenTarget::Color(Color::WHITE),
        GuiTweenOptions::default()
    ));
}

#[test]
fn isolated_spline_segment_follows_native_path_through_seek_yoyo_and_completion() {
    let (mut app, owner, view) = fixture(ObjectType::Image);
    let path = GPath::new(&[
        PathPoint::straight(10., 20.),
        PathPoint::spline(110., 20.),
        PathPoint::straight(210., 120.),
        PathPoint::straight(310., 120.),
    ]);
    assert!(app.world_mut().gui_mut(owner).unwrap().tween_with_options(
        GuiTweenTarget::Path(path),
        GuiTweenOptions {
            duration: 2.,
            repeat: 1,
            yoyo: true,
            ease: 0,
            ..default()
        }
    ));
    advance(&mut app, 1.);
    assert_eq!(position(&app, view), Vec2::new(160., 70.));
    app.world_mut()
        .gui_mut(view)
        .unwrap()
        .tween_mut(GuiTweenProperty::Xy)
        .unwrap()
        .set_paused(true);
    app.world_mut()
        .gui_mut(owner)
        .unwrap()
        .tween_mut(GuiTweenProperty::Xy)
        .unwrap()
        .seek(0.5);
    app.update();
    assert!((position(&app, view) - Vec2::new(95.35534, 20.)).length() < 0.001);
    app.world_mut()
        .gui_mut(owner)
        .unwrap()
        .tween_mut(GuiTweenProperty::Xy)
        .unwrap()
        .seek(3.);
    app.update();
    assert_eq!(position(&app, view), Vec2::new(160., 70.));
    app.world_mut()
        .gui_mut(view)
        .unwrap()
        .tween_mut(GuiTweenProperty::Xy)
        .unwrap()
        .finish();
    app.update();
    assert_eq!(position(&app, view), Vec2::new(10., 20.));
}
#[test]
fn coincident_path_anchors_use_native_origin_until_final_sample() {
    let (mut app, owner, view) = fixture(ObjectType::Image);
    app.world_mut().gui_mut(owner).unwrap().tween(
        GuiTweenTarget::Path(GPath::new(&[
            PathPoint::straight(40., 30.),
            PathPoint::straight(40., 30.),
        ])),
        1.,
        0,
    );
    advance(&mut app, 0.5);
    assert_eq!(position(&app, view), Vec2::ZERO);
    advance(&mut app, 0.5);
    assert_eq!(position(&app, view), Vec2::new(40., 30.));
}

#[test]
fn snapped_negative_positions_and_curves_use_native_half_ties() {
    for path in [false, true] {
        let (mut app, owner, view) = fixture(ObjectType::Graph);
        app.world_mut()
            .gui_mut(owner)
            .unwrap()
            .set_position(Vec2::new(-11., -21.));
        let target = if path {
            GuiTweenTarget::Path(GPath::new(&[
                PathPoint::bezier(-11., -21., Point::new(-10.5, -20.5)),
                PathPoint::straight(-10., -20.),
            ]))
        } else {
            GuiTweenTarget::Position(Vec2::new(-10., -20.))
        };
        assert!(app.world_mut().gui_mut(owner).unwrap().tween_with_options(
            target,
            GuiTweenOptions {
                duration: 1.,
                ease: 0,
                repeat: 1,
                yoyo: true,
                snapping: true,
                ..default()
            }
        ));
        let mut state = SystemState::<crate::GuiMut>::new(app.world_mut());
        {
            let mut edit = state.get_mut(app.world_mut()).unwrap();
            let mut tween = edit.tween_mut(owner, GuiTweenProperty::Xy).unwrap();
            tween.set_paused(true);
            tween.seek(0.5);
        }
        state.apply(app.world_mut());
        app.update();
        assert_eq!(position(&app, view), Vec2::new(-10., -20.), "path {path}");
        let node = app.world().get::<Node>(view).unwrap();
        assert_eq!(node.left, Val::Px(-10.));
        assert_eq!(node.top, Val::Px(-20.));
        {
            let mut edit = state.get_mut(app.world_mut()).unwrap();
            edit.tween_mut(view, GuiTweenProperty::Xy)
                .unwrap()
                .seek(1.5);
        }
        state.apply(app.world_mut());
        app.update();
        assert_eq!(position(&app, view), Vec2::new(-10., -20.));
        {
            let mut edit = state.get_mut(app.world_mut()).unwrap();
            let mut tween = edit.tween_mut(owner, GuiTweenProperty::Xy).unwrap();
            tween.set_snapping(false);
            tween.seek(1.5);
        }
        state.apply(app.world_mut());
        app.update();
        assert_eq!(position(&app, view), Vec2::new(-10.5, -20.5));
    }
}
