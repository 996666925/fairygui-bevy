use super::*;
use crate::widget::ControlData;

fn scene() -> (ObjectStore, Root) {
    let mut store = ObjectStore::new();
    let owner = store.create(ObjectType::Component);
    store.set_size(owner, 800., 600.);
    store.attach_to_stage(owner);
    (store, Root::new(owner))
}

#[test]
fn modal_layer_is_single_retained_graph_below_the_highest_modal() {
    let (mut store, mut root) = scene();
    let first = store.create(ObjectType::Component);
    let second = store.create(ObjectType::Component);
    let menu = store.create(ObjectType::Component);
    root.show_popup(&mut store, first, true);
    let layer = root.modal_layer().unwrap();
    assert_eq!(root.top_modal(), Some(first));
    assert_eq!(
        store.object(root.owner()).unwrap().children(),
        [layer, first]
    );
    let ControlData::Graph(graph) = store.object(layer).unwrap().control() else {
        panic!()
    };
    assert_eq!(graph.graph_type, 1);
    assert_eq!(graph.fill_color, RootDefaults::default().modal_layer_color);
    assert_eq!(graph.line_size, 0);
    assert_eq!(
        store.object(layer).unwrap().size(),
        crate::Size::new(800., 600.)
    );
    root.show_popup(&mut store, second, true);
    root.show_popup(&mut store, menu, false);
    assert_eq!(root.modal_layer(), Some(layer));
    assert_eq!(
        store.object(root.owner()).unwrap().children(),
        [first, layer, second, menu]
    );
    assert_eq!(root.popups().collect::<Vec<_>>(), [first, second, menu]);
    root.detach(&mut store, second);
    assert_eq!(
        store.object(root.owner()).unwrap().children(),
        [layer, first, menu]
    );
    root.detach(&mut store, first);
    assert!(store.object(layer).unwrap().parent().is_none());
    assert!(!store.is_on_stage(layer));
    root.show_popup(&mut store, first, true);
    assert_eq!(root.modal_layer(), Some(layer));
    assert_eq!(
        store.object(root.owner()).unwrap().children(),
        [menu, layer, first]
    );
}

#[test]
fn modal_layer_tracks_viewport_while_detached_and_preserves_live_color() {
    let (mut store, mut root) = scene();
    let window = store.create(ObjectType::Component);
    root.show_popup(&mut store, window, true);
    let layer = root.modal_layer().unwrap();
    root.set_popup_modal(&mut store, window, false);
    store.set_size(root.owner(), 500., 320.);
    assert_eq!(
        store.object(layer).unwrap().size(),
        crate::Size::new(500., 320.)
    );
    let color = Color::new(0.2, 0.3, 0.4, 0.5);
    store.set_graph(
        layer,
        GraphData {
            graph_type: 1,
            fill_color: color,
            ..Default::default()
        },
    );
    root.set_popup_modal(&mut store, window, true);
    assert_eq!(root.modal_layer(), Some(layer));
    let ControlData::Graph(graph) = store.object(layer).unwrap().control() else {
        panic!()
    };
    assert_eq!(graph.fill_color, color);
    assert!(store.is_on_stage(layer));
}

#[test]
fn top_modal_follows_sorted_children_and_reconciles_external_reordering() {
    let (mut store, mut root) = scene();
    let first = store.create(ObjectType::Component);
    let second = store.create(ObjectType::Component);
    store.set_sorting_order(first, 20);
    store.set_sorting_order(second, 5);
    root.show_popup(&mut store, first, true);
    root.show_popup(&mut store, second, true);
    assert_eq!(root.top_modal(), Some(first));
    store.set_sorting_order(second, 30);
    root.sync_modal_layer(&mut store);
    assert_eq!(root.top_modal(), Some(second));
    root.detach(&mut store, second);
    assert_eq!(root.top_modal(), Some(first));
    root.set_popup_modal(&mut store, first, false);
    assert_eq!(root.top_modal(), None);
}

#[test]
fn custom_root_defaults_are_captured_before_the_first_modal_is_shown() {
    let mut store = ObjectStore::new();
    let owner = store.create(ObjectType::Component);
    let color = Color::new(0.1, 0.2, 0.7, 0.4);
    let mut root = Root::with_defaults(
        owner,
        RootDefaults {
            modal_layer_color: color,
        },
    );
    assert!(root.modal_layer().is_none());
    let modal = store.create(ObjectType::Component);
    root.show_popup(&mut store, modal, true);
    let ControlData::Graph(graph) = store.object(root.modal_layer().unwrap()).unwrap().control()
    else {
        panic!()
    };
    assert_eq!(graph.fill_color, color);
}
