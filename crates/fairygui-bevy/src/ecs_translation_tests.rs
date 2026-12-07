use crate::prelude::*;
use bevy::{ecs::system::SystemState, prelude::*};

fn setup() -> (App, Handle<FuiAsset>, TranslationTable) {
    let package = crate::core::FuiPackage::parse(
        "Basics",
        include_bytes!("../../fairygui-demo/assets/ui/Basics.fui"),
    )
    .unwrap();
    let item = package
        .item(package.item_index_by_name("Demo_Text").unwrap())
        .unwrap();
    let xml = format!(
        r#"<resources>
      <string name="{}{}-n0">第一种语言</string>
      <string name="{}{}-n22-prompt">请输入姓名</string>
    </resources>"#,
        package.id(),
        item.id,
        package.id(),
        item.id
    );
    let translations = TranslationTable::from_xml(&xml).unwrap();
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        FairyGuiPlugin,
    ))
    .init_resource::<ButtonInput<MouseButton>>()
    .add_message::<bevy::input::mouse::MouseWheel>();
    app.world_mut().resource_mut::<GuiConfig>().translations = translations.clone();
    let asset = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .add(FuiAsset {
            package,
            res_key: "ui/Basics".into(),
        });
    (app, asset, translations)
}
fn child(app: &mut App, owner: Entity, name: &str) -> Entity {
    SystemState::<GuiQuery>::new(app.world_mut())
        .get(app.world())
        .unwrap()
        .child_by_name(owner, name)
        .unwrap()
}
fn text(app: &App, entity: Entity) -> &str {
    app.world().get::<GuiText>(entity).unwrap().value()
}
fn next_language(mut translations: TranslationTable) -> TranslationTable {
    // Existing keys remain stable across language files.
    let package = crate::core::FuiPackage::parse(
        "Basics",
        include_bytes!("../../fairygui-demo/assets/ui/Basics.fui"),
    )
    .unwrap();
    let item = package
        .item(package.item_index_by_name("Demo_Text").unwrap())
        .unwrap();
    translations.set(format!("{}{}-n0", package.id(), item.id), "Second language");
    translations
}

#[test]
fn config_translates_initial_ecs_values_and_preserves_existing_or_user_edited_text() {
    let (mut app, asset, translations) = setup();
    let first = app
        .world_mut()
        .spawn(GuiView::from_package(asset.clone(), "Demo_Text"))
        .id();
    app.update();
    let first_text = child(&mut app, first, "n0");
    let input = child(&mut app, first, "n22");
    assert_eq!(text(&app, first_text), "第一种语言");
    assert_eq!(
        app.world()
            .get::<GuiTextInputSettings>(input)
            .unwrap()
            .prompt_text
            .as_deref(),
        Some("请输入姓名")
    );
    app.world_mut().resource_mut::<GuiConfig>().translations = next_language(translations);
    let second = app
        .world_mut()
        .spawn(GuiView::from_package(asset, "Demo_Text"))
        .id();
    app.update();
    let second_text = child(&mut app, second, "n0");
    assert_eq!(text(&app, second_text), "Second language");
    assert_eq!(text(&app, first_text), "第一种语言");
    app.world_mut()
        .get_mut::<GuiText>(first_text)
        .unwrap()
        .set("用户修改");
    app.world_mut()
        .resource_mut::<GuiConfig>()
        .translations
        .clear();
    app.update();
    assert_eq!(text(&app, first_text), "用户修改");
    assert_eq!(text(&app, second_text), "Second language");
}

#[test]
fn asynchronous_root_retains_translation_snapshot_until_all_views_are_ready() {
    let (mut app, asset, translations) = setup();
    let owner = app
        .world_mut()
        .spawn(GuiView::from_package(asset, "Demo_Text").with_build_budget(1))
        .id();
    app.update();
    assert!(app.world().get::<GuiReady>(owner).is_none());
    app.world_mut().resource_mut::<GuiConfig>().translations = next_language(translations);
    for _ in 0..256 {
        app.update();
        if app.world().get::<GuiReady>(owner).is_some() {
            break;
        }
    }
    let text_entity = child(&mut app, owner, "n0");
    assert_eq!(text(&app, text_entity), "第一种语言");
}
