use super::*;
use crate::{geom::Size, object::RelationType, package::ObjectType};

fn child(store: &mut ObjectStore, parent: GObjectId, kind: ObjectType, name: &str) -> GObjectId {
    let child = store.create(kind);
    store.set_name(child, name);
    store.set_parent(child, Some(parent));
    child
}
fn pane(store: &mut ObjectStore) -> (GObjectId, GObjectId, GObjectId, GObjectId, GObjectId) {
    let content = store.create(ObjectType::Component);
    store.set_size(content, 320., 240.);
    let frame = child(store, content, ObjectType::Component, "frame");
    let close = child(store, frame, ObjectType::Button, "closeButton");
    let drag = child(store, frame, ObjectType::Graph, "dragArea");
    let area = child(store, frame, ObjectType::Graph, "contentArea");
    (content, frame, close, drag, area)
}

#[test]
fn replacement_detaches_without_disposing_and_retains_size_relations() {
    let mut store = ObjectStore::new();
    let owner = store.create(ObjectType::Component);
    let mut window = Window::new(owner);
    let (first, first_frame, _, first_drag, _) = pane(&mut store);
    assert!(window.set_content(&mut store, Some(first)));
    assert_eq!(store.size_of(owner), Some(Size::new(320., 240.)));
    assert!(store.has_relation(first, owner, RelationType::Size));
    assert_eq!(window.frame(), Some(first_frame));
    store.set_size(first_drag, 100., 20.);
    assert!(
        matches!(store.object(first_drag).unwrap().control(), crate::widget::ControlData::Graph(g) if g.graph_type == 1)
    );

    let (second, frame, close, drag, area) = pane(&mut store);
    store.set_size(second, 460., 350.);
    assert!(window.set_content(&mut store, Some(second)));
    assert_eq!(store.object(first).unwrap().parent(), None);
    assert_eq!(store.object(first_frame).unwrap().parent(), Some(first));
    assert_eq!(store.object(second).unwrap().parent(), Some(owner));
    assert_eq!(store.size_of(owner), Some(Size::new(460., 350.)));
    assert_eq!(
        (
            window.frame(),
            window.close_button(),
            window.drag_area(),
            window.content_area()
        ),
        (Some(frame), Some(close), Some(drag), Some(area))
    );
    // Native retains the old pane's relation even while detached.
    assert_eq!(store.size_of(first), Some(Size::new(460., 350.)));
    store.set_size(owner, 510., 380.);
    assert_eq!(store.size_of(first), Some(Size::new(510., 380.)));
    assert_eq!(store.size_of(second), Some(Size::new(510., 380.)));

    // Reassigning the same pane must not resize the window or rebind named parts.
    store.set_name(close, "renamed");
    store.set_size(second, 12., 13.);
    assert!(window.set_content(&mut store, Some(second)));
    assert_eq!(store.size_of(owner), Some(Size::new(510., 380.)));
    assert_eq!(window.close_button(), Some(close));
    assert!(window.set_content(&mut store, None));
    assert_eq!(store.object(second).unwrap().parent(), None);
    assert_eq!(window.frame(), Some(frame));
    assert_eq!(window.close_button(), Some(close));
    assert!(window.set_content(&mut store, Some(first)));
    assert_eq!(window.frame(), Some(first_frame));
}

#[test]
fn frameless_and_empty_frame_follow_native_reference_rules() {
    let mut store = ObjectStore::new();
    let owner = store.create(ObjectType::Component);
    let mut window = Window::new(owner);
    let (content, _, close, drag, area) = pane(&mut store);
    assert!(window.set_content(&mut store, Some(content)));
    let frameless = store.create(ObjectType::Component);
    assert!(window.set_content(&mut store, Some(frameless)));
    assert_eq!(window.frame(), None);
    assert_eq!(
        (
            window.close_button(),
            window.drag_area(),
            window.content_area()
        ),
        (Some(close), Some(drag), Some(area))
    );
    let empty = store.create(ObjectType::Component);
    let frame = child(&mut store, empty, ObjectType::Component, "frame");
    assert!(window.set_content(&mut store, Some(empty)));
    assert_eq!(window.frame(), Some(frame));
    assert_eq!(
        (
            window.close_button(),
            window.drag_area(),
            window.content_area()
        ),
        (None, None, None)
    );
}

#[test]
fn invalid_content_is_rejected_before_detaching_or_resizing() {
    let mut store = ObjectStore::new();
    let ancestor = store.create(ObjectType::Component);
    let owner = child(&mut store, ancestor, ObjectType::Component, "window");
    let mut window = Window::new(owner);
    let (content, frame, _, _, _) = pane(&mut store);
    assert!(window.set_content(&mut store, Some(content)));
    let text = store.create(ObjectType::Text);
    let removed = store.create(ObjectType::Component);
    store.remove(removed);
    for invalid in [owner, ancestor, text, removed] {
        assert!(!window.set_content(&mut store, Some(invalid)));
        assert_eq!(window.content(), Some(content));
        assert_eq!(window.frame(), Some(frame));
        assert_eq!(store.object(content).unwrap().parent(), Some(owner));
        assert_eq!(store.size_of(owner), Some(Size::new(320., 240.)));
    }
}

#[test]
fn modal_wait_relayouts_on_request_and_preserves_position_without_content_area() {
    let mut store = ObjectStore::new();
    let owner = store.create(ObjectType::Component);
    let mut window = Window::new(owner);
    let (content, frame, _, _, area) = pane(&mut store);
    store.set_xy(content, 7., 9.);
    store.set_xy(frame, 11., 13.);
    store.set_xy(area, 17., 19.);
    store.set_size(area, 200., 100.);
    assert!(window.set_content(&mut store, Some(content)));
    let wait = store.create(ObjectType::Component);
    window.set_modal_wait_pane(wait);
    window.show_modal_wait(&mut store, 1);
    assert_eq!(store.position_of(wait), Some(Point::new(35., 41.)));
    assert_eq!(store.size_of(wait), Some(Size::new(200., 100.)));
    let (replacement, new_frame, _, _, new_area) = pane(&mut store);
    store.set_xy(new_frame, 30., 40.);
    store.set_xy(new_area, 5., 6.);
    store.set_size(new_area, 150., 120.);
    assert!(window.set_content(&mut store, Some(replacement)));
    assert_eq!(store.size_of(wait), Some(Size::new(200., 100.)));
    window.show_modal_wait(&mut store, 2);
    assert_eq!(store.position_of(wait), Some(Point::new(35., 46.)));
    assert_eq!(store.size_of(wait), Some(Size::new(150., 120.)));
    let empty = store.create(ObjectType::Component);
    child(&mut store, empty, ObjectType::Component, "frame");
    store.set_size(empty, 400., 300.);
    assert!(window.set_content(&mut store, Some(empty)));
    window.show_modal_wait(&mut store, 3);
    assert_eq!(store.position_of(wait), Some(Point::new(35., 46.)));
    assert_eq!(store.size_of(wait), Some(Size::new(400., 300.)));
}

#[test]
fn clearing_part_bindings_retains_objects_and_wait_area_changes_apply_on_next_request() {
    let mut store = ObjectStore::new();
    let owner = store.create(ObjectType::Component);
    let mut window = Window::new(owner);
    let (content, frame, close, drag, area) = pane(&mut store);
    assert!(window.set_content(&mut store, Some(content)));
    let wait = store.create(ObjectType::Component);
    window.set_modal_wait_pane(wait);
    store.set_xy(frame, 11., 13.);
    store.set_xy(area, 17., 19.);
    store.set_size(area, 140., 90.);
    window.show_modal_wait(&mut store, 1);
    let original_position = store.position_of(wait);
    window.set_close_button(None);
    window.set_drag_area(&mut store, None);
    window.set_content_area(None);
    assert!(store.contains(close) && store.contains(drag) && store.contains(area));
    assert_eq!(window.close_button(), None);
    assert_eq!(window.drag_area(), None);
    assert_eq!(window.content_area(), None);
    assert_eq!(store.size_of(wait), Some(Size::new(140., 90.)));
    window.show_modal_wait(&mut store, 2);
    assert_eq!(store.size_of(wait), store.size_of(owner));
    assert_eq!(store.position_of(wait), original_position);
    let alternate = child(&mut store, frame, ObjectType::Graph, "alternate");
    store.set_xy(alternate, 7., 9.);
    store.set_size(alternate, 120., 80.);
    window.set_close_button(Some(alternate));
    window.set_content_area(Some(alternate));
    assert_eq!(store.size_of(wait), store.size_of(owner));
    window.show_modal_wait(&mut store, 3);
    assert_eq!(store.size_of(wait), Some(Size::new(120., 80.)));
    assert_eq!(store.position_of(wait), Some(Point::new(18., 22.)));
}
