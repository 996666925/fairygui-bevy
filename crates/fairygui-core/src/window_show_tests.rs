use super::*;
use crate::package::ObjectType;

fn scene() -> (ObjectStore, Root, Window) {
    let mut store = ObjectStore::new();
    let root = store.create(ObjectType::Component);
    store.set_size(root, 1000., 800.);
    let owner = store.create(ObjectType::Component);
    store.set_size(owner, 400., 300.);
    (store, Root::new(root), Window::new(owner))
}

#[test]
fn show_corrects_only_fully_offscreen_bounds_in_native_unscaled_coordinates() {
    let (mut store, mut root, mut window) = scene();
    store.set_scale(window.owner(), 2., 0.5);
    store.set_pivot(window.owner(), 0.5, 0.5, true);
    let xs = [
        (-401., 0.),
        (-400., -400.),
        (-399., -399.),
        (-1., -1.),
        (0., 0.),
        (999., 999.),
        (1000., 1000.),
        (1001., 600.),
    ];
    let ys = [
        (-301., 0.),
        (-300., -300.),
        (-299., -299.),
        (-1., -1.),
        (0., 0.),
        (799., 799.),
        (800., 800.),
        (801., 500.),
    ];
    for (x, expected_x) in xs {
        for (y, expected_y) in ys {
            store.set_xy(window.owner(), x, y);
            window.show(&mut store, &mut root, false);
            let object = store.object(window.owner()).unwrap();
            assert_eq!(
                object.position(),
                Point::new(expected_x, expected_y),
                "input ({x}, {y})"
            );
            assert_eq!((object.scale_x(), object.scale_y()), (2., 0.5));
            assert!(object.pivot_as_anchor());
            assert_eq!(root.popups().collect::<Vec<_>>(), [window.owner()]);
        }
    }
    store.set_size(window.owner(), 1400., 1000.);
    store.set_xy(window.owner(), 1001., 801.);
    window.show(&mut store, &mut root, false);
    assert_eq!(
        store.object(window.owner()).unwrap().position(),
        Point::new(-400., -200.)
    );
}

#[test]
fn show_raises_above_popups_and_toggle_only_hides_a_topmost_window() {
    let (mut store, mut root, mut first) = scene();
    let owner = store.create(ObjectType::Component);
    let mut second = Window::new(owner);
    assert!(!first.is_top(&store));
    first.show(&mut store, &mut root, false);
    second.show(&mut store, &mut root, false);
    first.toggle(&mut store, &mut root, false);
    assert!(first.is_showing() && first.is_top(&store));
    assert_eq!(
        root.popups().collect::<Vec<_>>(),
        [second.owner(), first.owner()]
    );
    let menu = store.create(ObjectType::Component);
    root.show_popup(&mut store, menu, false);
    assert!(!first.is_top(&store));
    first.toggle(&mut store, &mut root, false);
    assert!(first.is_showing() && first.is_top(&store));
    assert_eq!(
        root.popups().collect::<Vec<_>>(),
        [second.owner(), menu, first.owner()]
    );
    first.toggle(&mut store, &mut root, false);
    assert!(!first.is_showing() && !first.is_top(&store));
    assert_eq!(root.popups().collect::<Vec<_>>(), [second.owner(), menu]);
    first.toggle(&mut store, &mut root, false);
    assert!(first.is_showing() && first.is_top(&store));
    first.show(&mut store, &mut root, true);
    assert_eq!(
        root.popups().collect::<Vec<_>>(),
        [second.owner(), menu, first.owner()]
    );
    assert_eq!(root.top_modal(), Some(first.owner()));
}
