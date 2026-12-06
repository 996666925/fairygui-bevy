use super::*;
use crate::{
    object::ObjectStore,
    package::{FuiPackage, LoadContext, ObjectType},
    widget::ControlData,
};

fn count(store: &ObjectStore, id: GObjectId) -> i32 {
    let ControlData::ComboBox(data) = store.object(id).unwrap().control() else {
        panic!("expected combo")
    };
    data.visible_item_count
}

#[test]
fn defaults_are_captured_by_new_combos_and_positive_instance_counts_take_priority() {
    let mut store = ObjectStore::new();
    assert_eq!(store.combo_box_defaults().visible_item_count, 10);
    let original = store.create(ObjectType::ComboBox);
    for default in [-3, 0, 4, 15] {
        store.set_combo_box_defaults(ComboBoxDefaults {
            visible_item_count: default,
        });
        for exported in [-1i32, 0, 1, 3, 20] {
            let id = store.create(ObjectType::ComboBox);
            assert_eq!(count(&store, id), default);
            // GComboBox.setup_afterAdd block 6: no items/title/icon/color.
            let mut bytes = vec![0; 16];
            bytes[0] = 7;
            bytes[1] = 1;
            bytes[14..16].copy_from_slice(&16u16.to_be_bytes());
            bytes.push(13); // ObjectType::ComboBox in the package format.
            bytes.extend(0i16.to_be_bytes());
            bytes.extend(65534u16.to_be_bytes());
            bytes.extend(65534u16.to_be_bytes());
            bytes.push(0);
            bytes.extend(exported.to_be_bytes());
            bytes.push(0);
            bytes.extend((-1i16).to_be_bytes());
            read_combo(
                &mut store,
                id,
                &mut ByteBuffer::new(&bytes),
                &StringTable::new(),
                0,
            )
            .unwrap();
            assert_eq!(
                count(&store, id),
                if exported > 0 { exported } else { default }
            );
        }
    }
    assert_eq!(count(&store, original), 10);
}

#[test]
fn package_and_async_construction_preserve_the_captured_default() {
    let package =
        FuiPackage::parse("Basics", include_bytes!("../../tests/fixtures/Basics.fui")).unwrap();
    let index = package.item_index_by_name("ComboBox").unwrap();
    let mut store = ObjectStore::new();
    store.set_combo_box_defaults(ComboBoxDefaults {
        visible_item_count: 4,
    });
    let root =
        crate::widget::create_from_package(&mut store, &package, index, &LoadContext::none())
            .unwrap();
    assert_eq!(count(&store, root), 4);
    let mut builder = crate::async_build::AsyncBuilder::new([index], 1);
    for step in 0..1000 {
        store.set_combo_box_defaults(ComboBoxDefaults {
            visible_item_count: 20 + step,
        });
        if builder.advance(&mut store, &package, &LoadContext::none()) {
            assert_eq!(count(&store, builder.roots()[0]), 20 + step);
            assert_eq!(count(&store, root), 4);
            return;
        }
    }
    panic!("async construction did not finish");
}
