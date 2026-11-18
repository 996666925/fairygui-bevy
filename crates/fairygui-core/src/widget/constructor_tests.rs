use super::*;
use crate::{
    binary::{ByteBuffer, StringTable},
    object::ObjectStore,
    package::ObjectType,
};

#[test]
fn type_constructors_use_native_text_input_loader_list_and_tree_defaults() {
    let mut store = ObjectStore::new();
    for kind in [
        ObjectType::Text,
        ObjectType::RichText,
        ObjectType::InputText,
    ] {
        let id = store.create(kind);
        let text = store.object_text_field(id).unwrap();
        assert_eq!((text.font_size, text.leading), (12, 2));
        assert_eq!(text.color, crate::color::Color::from_rgba8(0, 0, 0, 255));
        assert_eq!(text.html_enabled, kind == ObjectType::RichText);
        assert_eq!(text.single_line, kind == ObjectType::InputText);
        assert_eq!(
            text.auto_size,
            if kind == ObjectType::InputText { 0 } else { 1 }
        );
        assert_eq!(
            text.vertical_align,
            if kind == ObjectType::InputText { 1 } else { 0 }
        );
    }
    let loader = store.create(ObjectType::Loader);
    assert_eq!(store.animation_state(loader), Some((true, 0)));
    assert_eq!(store.animation_time_scale(loader), Some(1.));
    for kind in [ObjectType::List, ObjectType::Tree] {
        let id = store.create(kind);
        assert!(store.list_layout_settings(id).unwrap().auto_resize_item);
        assert!(
            store
                .object(id)
                .unwrap()
                .control()
                .component()
                .unwrap()
                .opaque
        );
        assert_eq!(store.list_selection(id), Some(-1));
        if let ControlData::Tree(tree) = store.object(id).unwrap().control() {
            assert_eq!(tree.indent, 15);
            assert_eq!(tree.click_to_expand, 0);
        }
    }
}

#[test]
fn default_list_items_follow_the_view_width_and_explicit_opt_out_retains_item_widths() {
    let mut store = ObjectStore::new();
    let list = store.create(ObjectType::List);
    store.set_size(list, 240., 160.);
    let children: Vec<_> = [50., 80.]
        .into_iter()
        .map(|width| {
            let child = store.create(ObjectType::Component);
            store.set_size(child, width, 20.);
            store.set_parent(child, Some(list));
            child
        })
        .collect();
    store.layout_list(list);
    assert!(
        children
            .iter()
            .all(|&child| store.object(child).unwrap().width() == 240.)
    );
    let mut settings = store.list_layout_settings(list).unwrap();
    settings.auto_resize_item = false;
    store.set_list_layout_settings(list, settings);
    for (&child, width) in children.iter().zip([50., 80.]) {
        store.set_size(child, width, 20.);
    }
    store.layout_list(list);
    assert_eq!(store.object(children[0]).unwrap().width(), 50.);
    assert_eq!(store.object(children[1]).unwrap().width(), 80.);
}

#[test]
fn explicit_list_and_tree_records_override_their_native_constructor_values() {
    let ControlData::List(mut list) = ControlData::for_kind(ObjectType::List) else {
        unreachable!()
    };
    let mut bytes = vec![0; 20];
    bytes[0] = 9;
    bytes[1] = 1;
    bytes[12..14].copy_from_slice(&20u16.to_be_bytes());
    bytes.extend_from_slice(&[0; 16]); // fixed-width rows and default layout
    bytes.extend_from_slice(&[0, 0, 0]); // no margin, visible overflow, no softness
    super::list::read_list(
        &mut list,
        &mut ByteBuffer::new(&bytes),
        &StringTable::new(),
        0,
        false,
        crate::scroll::ScrollDefaults::default(),
    )
    .unwrap();
    assert!(!list.auto_resize_item);

    let ControlData::Tree(mut tree) = ControlData::for_kind(ObjectType::Tree) else {
        unreachable!()
    };
    let mut bytes = vec![0; 22];
    bytes[0] = 10;
    bytes[1] = 1;
    bytes[20..22].copy_from_slice(&22u16.to_be_bytes());
    bytes.extend_from_slice(&7i32.to_be_bytes());
    bytes.push(1);
    super::tree::read_tree(
        &mut tree,
        &mut ByteBuffer::new(&bytes),
        &StringTable::new(),
        0,
        crate::scroll::ScrollDefaults::default(),
    )
    .unwrap();
    assert_eq!(tree.indent, 7);
    assert_eq!(tree.click_to_expand, 1);
    assert_eq!(TextFieldData::default().font_size, 0);
    assert!(!ListData::default().auto_resize_item);
}
