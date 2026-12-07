//! Editor XML translations through real font measurement and rendering.
use super::*;

#[derive(Resource, Default)]
struct State {
    asset: Option<Handle<FuiAsset>>,
    owners: Vec<Entity>,
    step: u8,
    frame: u32,
    since: u32,
}
pub(super) fn install(app: &mut App) {
    app.init_resource::<State>()
        .add_systems(
            Startup,
            |assets: Res<AssetServer>, mut state: ResMut<State>| {
                state.asset = Some(assets.load("ui/Basics.fui"));
            },
        )
        .add_systems(GuiSchedule::AfterSync, drive);
}
fn table(package: &fairygui_core::FuiPackage, second: bool) -> TranslationTable {
    let item = package
        .item(package.item_index_by_name("Demo_Text").unwrap())
        .unwrap();
    let prefix = format!("{}{}", package.id(), item.id);
    let (plain, rich, prompt) = if second {
        (
            "Second language",
            "[b]Translated rich text[/b]",
            "Your name",
        )
    } else {
        (
            "编辑器多语言文本",
            "[b]编辑器多语言富文本[/b]",
            "请输入姓名",
        )
    };
    TranslationTable::from_xml(&format!(
        r#"<resources>
        <string name="{prefix}-n0">{plain}</string>
        <string name="{prefix}-n5"><![CDATA[{rich}]]></string>
        <string name="{prefix}-n22-prompt">{prompt}</string>
    </resources>"#
    ))
    .unwrap()
}
#[allow(clippy::too_many_arguments)]
fn drive(
    mut state: ResMut<State>,
    demo: Res<Demo>,
    assets: Res<Assets<FuiAsset>>,
    mut config: ResMut<GuiConfig>,
    gui: GuiQuery,
    mut edit: GuiMut,
    nodes: Query<&ComputedNode>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    time: Res<Time<bevy::time::Real>>,
) {
    state.frame += 1;
    assert!(
        time.elapsed_secs_f64() < 90.,
        "translation smoke timed out at {}",
        state.step
    );
    let elapsed = state.frame - state.since;
    let Some(asset) = state.asset.clone() else {
        return;
    };
    let Some(package) = assets.get(&asset).map(|asset| &asset.package) else {
        return;
    };
    let mut next = false;
    match state.step {
        0 => {
            let Some(menu) = demo.menu_owner.filter(|&owner| gui.view(owner).is_some()) else {
                return;
            };
            edit.get_mut(menu).unwrap().set_visible(false);
            config.translations = table(package, false);
            state.owners.push(
                commands
                    .spawn(
                        GuiView::from_package(asset, "Demo_Text")
                            .with_position(Vec2::new(50., 50.))
                            .with_build_budget(1),
                    )
                    .id(),
            );
            next = true;
        }
        1 if elapsed >= 20 && gui.view(state.owners[0]).is_some() => {
            let owner = state.owners[0];
            let plain = gui.child_by_name(owner, "n0").unwrap();
            assert_eq!(gui.text(plain), Some("编辑器多语言文本"));
            // A budgeted root can finish in this Update. Its first Bevy layout
            // runs in PostUpdate; wait for actual geometry before capturing it.
            if nodes.get(plain).unwrap().size().x <= 0. {
                return;
            }
            assert_eq!(
                gui.text(gui.child_by_name(owner, "n5").unwrap()),
                Some("[b]编辑器多语言富文本[/b]")
            );
            assert_eq!(
                gui.input_settings(gui.child_by_name(owner, "n22").unwrap())
                    .unwrap()
                    .prompt_text
                    .as_deref(),
                Some("请输入姓名")
            );
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk("target/fairygui-demo-translations-zh.png"));
            next = true;
        }
        2 if elapsed >= 8 => {
            config.translations = table(package, true);
            edit.get_mut(state.owners[0]).unwrap().set_visible(false);
            state.owners.push(
                commands
                    .spawn(
                        GuiView::from_package(asset, "Demo_Text")
                            .with_position(Vec2::new(50., 50.)),
                    )
                    .id(),
            );
            next = true;
        }
        3 if elapsed >= 20 && gui.view(state.owners[1]).is_some() => {
            assert_eq!(
                gui.text(gui.child_by_name(state.owners[0], "n0").unwrap()),
                Some("编辑器多语言文本")
            );
            let owner = state.owners[1];
            assert_eq!(
                gui.text(gui.child_by_name(owner, "n0").unwrap()),
                Some("Second language")
            );
            assert_eq!(
                gui.input_settings(gui.child_by_name(owner, "n22").unwrap())
                    .unwrap()
                    .prompt_text
                    .as_deref(),
                Some("Your name")
            );
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk("target/fairygui-demo-translations-en.png"));
            next = true;
        }
        4 if elapsed >= 8 => {
            for &owner in &state.owners {
                commands.entity(owner).despawn();
            }
            next = true;
        }
        5 if elapsed >= 8 => {
            assert!(state.owners.iter().all(|&owner| gui.view(owner).is_none()));
            println!(
                "demo smoke PASSED: editor XML translations, asynchronous construction, first-frame text, rich text, input prompts, language isolation and cleanup"
            );
            exit.write(AppExit::Success);
            next = true;
        }
        _ => {}
    }
    if next {
        state.step += 1;
        state.since = state.frame;
    }
}
