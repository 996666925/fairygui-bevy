use super::*;
use crate::{
    async_build::AsyncBuilder,
    object::ObjectStore,
    package::{FuiPackage, LoadContext, PackageRegistry},
    widget::{self, ControlData},
};

fn package() -> FuiPackage {
    FuiPackage::parse(
        "Basics",
        include_bytes!("../../fairygui-demo/assets/ui/Basics.fui"),
    )
    .unwrap()
}
fn key(package: &FuiPackage, name: &str, element: &str) -> String {
    format!(
        "{}{}-{element}",
        package.id(),
        package
            .item(package.item_index_by_name(name).unwrap())
            .unwrap()
            .id
    )
}
fn build(
    store: &mut ObjectStore,
    package: &FuiPackage,
    name: &str,
    table: TranslationTable,
) -> crate::object::GObjectId {
    let context = LoadContext {
        translations: Some(std::sync::Arc::new(table)),
        ..LoadContext::none()
    };
    widget::create_from_package(
        store,
        package,
        package.item_index_by_name(name).unwrap(),
        &context,
    )
    .unwrap()
}

#[test]
fn xml_preserves_content_decodes_entities_and_rejects_malformed_input() {
    let table = TranslationTable::from_xml(
        r#"<?xml version="1.0"?>
        <resources>
          <string name="pkgitem-n1">first</string>
          <string name="ignored">ignored</string>
          <string name="pkgitem-n1"> A &amp; B <![CDATA[<b>汉字</b>]]>&#xA;C </string>
          <string name="pkgitem-n2"/>
          <group><string name="pkgitem-n3">nested ignored</string></group>
        </resources>"#,
    )
    .unwrap();
    assert_eq!(table.len(), 2);
    assert_eq!(table.get("pkgitem-n1"), Some(" A & B <b>汉字</b>\nC "));
    assert_eq!(table.get("pkgitem-n2"), Some(""));
    assert_eq!(
        table
            .component("pkg", "item")
            .unwrap()
            .get("n1")
            .map(String::as_str),
        table.get("pkgitem-n1")
    );
    assert!(TranslationTable::from_xml("<resources><string></resources>").is_err());
    assert!(TranslationTable::from_xml("<different/>").is_err());
    let mut empty = table;
    empty.clear();
    assert!(empty.component("pkg", "item").is_none());
}

#[test]
fn exported_text_rich_text_and_prompt_are_localized_without_mutating_package_or_other_instances() {
    let package = package();
    let mut translations = TranslationTable::new();
    translations.set(key(&package, "Demo_Text", "n0"), "自动尺寸文本");
    translations.set(key(&package, "Demo_Text", "n5"), "[b]本地化富文本[/b]");
    translations.set(key(&package, "Demo_Text", "n22-prompt"), "请输入姓名");
    let mut store = ObjectStore::new();
    let root = build(&mut store, &package, "Demo_Text", translations);
    for (name, expected) in [("n0", "自动尺寸文本"), ("n5", "[b]本地化富文本[/b]")] {
        assert_eq!(
            store.object_text(store.child_by_name(root, name).unwrap()),
            Some(expected)
        );
    }
    let input = store.child_by_name(root, "n22").unwrap();
    let ControlData::TextInput(input) = store.object(input).unwrap().control() else {
        panic!("input")
    };
    assert_eq!(input.prompt_text.as_deref(), Some("请输入姓名"));
    let original = build(&mut store, &package, "Demo_Text", TranslationTable::new());
    assert_eq!(
        store.object_text(store.child_by_name(original, "n0").unwrap()),
        Some("Auto Size text")
    );
    assert_eq!(
        store.object_text(store.child_by_name(root, "n0").unwrap()),
        Some("自动尺寸文本")
    );
}

#[test]
fn compound_titles_and_combo_items_use_instance_translation_keys() {
    let package = package();
    let mut table = TranslationTable::new();
    for (name, element, value) in [
        ("Demo_Label", "n4", "你好世界"),
        ("Demo_Button", "n16", "启用"),
        ("Demo_Button", "n16-0", "禁用"),
        ("Demo_ComboBox", "n1-0", "第一项"),
        ("Demo_ComboBox", "n1-1", "第二项"),
    ] {
        table.set(key(&package, name, element), value);
    }
    let mut store = ObjectStore::new();
    let labels = build(&mut store, &package, "Demo_Label", table.clone());
    assert_eq!(
        store.object_text(store.child_by_name(labels, "n4").unwrap()),
        Some("你好世界")
    );
    let buttons = build(&mut store, &package, "Demo_Button", table.clone());
    let button = store.child_by_name(buttons, "n16").unwrap();
    let ControlData::Button(data) = store.object(button).unwrap().control() else {
        panic!("button")
    };
    assert_eq!(data.title, "启用");
    assert_eq!(data.selected_title.as_deref(), Some("禁用"));
    let combos = build(&mut store, &package, "Demo_ComboBox", table);
    let combo = store.child_by_name(combos, "n1").unwrap();
    let ControlData::ComboBox(data) = store.object(combo).unwrap().control() else {
        panic!("combo")
    };
    assert_eq!(&data.items[..2], ["第一项", "第二项"]);
    assert_eq!(store.object_text(combo), Some("第一项"));
}

#[test]
fn registry_defaults_and_async_context_snapshot_localize_the_same_nested_tree() {
    let package = package();
    let mut registry = PackageRegistry::new();
    let mut table = TranslationTable::new();
    table.set(key(&package, "Demo_Label", "n4"), "分帧标题");
    registry.set_translations(table);
    let context = registry.load_context(&package);
    let index = package.item_index_by_name("Demo_Label").unwrap();
    let mut store = ObjectStore::new();
    let direct = widget::create_from_package_with_registry(
        &mut store,
        &package,
        index,
        &LoadContext::none(),
        &registry,
    )
    .unwrap();
    assert_eq!(
        store.object_text(store.child_by_name(direct, "n4").unwrap()),
        Some("分帧标题")
    );
    let mut builder = AsyncBuilder::new([index], 1);
    assert!(!builder.advance_with_registry(&mut store, &package, &context, &registry));
    registry.set_translations(TranslationTable::new());
    while !builder.advance_with_registry(
        &mut store,
        &package,
        &registry.load_context(&package),
        &registry,
    ) {}
    assert_eq!(builder.failures(), 0);
    let root = builder.roots()[0];
    assert_eq!(
        store.object_text(store.child_by_name(root, "n4").unwrap()),
        Some("分帧标题")
    );
}

#[test]
fn translated_text_gears_are_applied_before_initial_controller_state_and_survive_page_changes() {
    let package = FuiPackage::parse(
        "PullToRefresh",
        include_bytes!("../../fairygui-demo/assets/ui/PullToRefresh.fui"),
    )
    .unwrap();
    let mut table = TranslationTable::new();
    for (suffix, value) in [
        ("texts_0", "下拉刷新"),
        ("texts_1", "松开刷新"),
        ("texts_2", "加载中"),
        ("texts_def", "默认刷新文字"),
    ] {
        table.set(key(&package, "Header", &format!("n1_n3qd-{suffix}")), value);
    }
    let mut store = ObjectStore::new();
    let root = build(&mut store, &package, "Header", table);
    let text = store.child_by_name(root, "n1").unwrap();
    assert_eq!(store.object_text(text), Some("下拉刷新"));
    for (page, expected) in [
        (0, "下拉刷新"),
        (1, "松开刷新"),
        (3, "默认刷新文字"),
        (2, "加载中"),
    ] {
        store.set_controller_page_index(root, "c1", page);
        assert_eq!(store.object_text(text), Some(expected));
    }
}
