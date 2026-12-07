//! Duplicate package URLs keep the registered asset source in a real window.
use super::*;
use fairygui_bevy::core::package::PackageItemType;

#[derive(Resource, Default)]
struct State {
    frame: u32,
    since: u32,
    step: u8,
    source: Option<Handle<FuiAsset>>,
    selected: Option<Handle<FuiAsset>>,
    duplicate: Option<Handle<FuiAsset>>,
    panel: Option<Entity>,
    owners: Vec<Entity>,
    urls: Vec<[String; 2]>,
}
pub(super) fn install(app: &mut App) {
    app.init_resource::<State>().add_systems(PreUpdate, drive);
}
#[allow(clippy::too_many_arguments)]
fn drive(
    mut state: ResMut<State>,
    demo: Res<Demo>,
    mut runtime: NonSendMut<GuiRuntime>,
    mut assets: ResMut<Assets<FuiAsset>>,
    server: Res<AssetServer>,
    roots: Query<&fairygui_bevy::GuiRootInstance>,
    views: Query<&GuiRootView>,
    states: Query<&GuiLoaderState>,
    children: Query<&Children>,
    images: Query<&ImageNode>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    state.frame += 1;
    assert!(
        state.frame < 1500,
        "package asset smoke timed out at step {}",
        state.step
    );
    let elapsed = state.frame - state.since;
    let mut next = false;
    match state.step {
        0 => {
            state.source = Some(server.load("ui/Bag.fui"));
            next = true;
        }
        1 if demo.menu.is_some() && assets.get(state.source.as_ref().unwrap()).is_some() => {
            let source = state.source.as_ref().unwrap().clone();
            let package = assets.get(&source).unwrap().package.clone();
            let duplicate = assets.add(FuiAsset {
                package: package.clone(),
                res_key: "missing/Bag".into(),
            });
            let first = assets
                .iter()
                .find(|(_, asset)| asset.package.id() == package.id())
                .unwrap()
                .0;
            let (selected, other) = if first == source.id() {
                (duplicate, source)
            } else {
                (source, duplicate)
            };
            assets.get_mut(&selected).unwrap().res_key = "ui/Bag".into();
            assets.get_mut(&other).unwrap().res_key = "missing/Bag".into();
            runtime.register_package(selected.clone(), &package);
            runtime.register_package(other.clone(), &package);
            state.selected = Some(selected);
            state.duplicate = Some(other);
            if let Some(menu) = demo.menu.and_then(|index| runtime.root_object(index)) {
                runtime.store_mut().set_visible(menu, false);
            }
            let panel = commands
                .spawn(
                    FairyGuiRoot::from_type(fairygui_bevy::core::package::ObjectType::Component)
                        .with_window_size(),
                )
                .id();
            state.panel = Some(panel);
            for (i, kind) in [
                PackageItemType::Image,
                PackageItemType::MovieClip,
                PackageItemType::Component,
            ]
            .into_iter()
            .enumerate()
            {
                let item = package
                    .items()
                    .iter()
                    .find(|item| item.item_type == kind && !item.name.is_empty())
                    .unwrap();
                let urls = [
                    format!("ui://{}{}", package.id(), item.id),
                    format!("ui://{}/{}", package.name(), item.name),
                ];
                state.owners.push(
                    commands
                        .spawn((
                            FairyGuiRoot::from_type(
                                fairygui_bevy::core::package::ObjectType::Loader,
                            )
                            .with_parent(panel)
                            .with_position(Vec2::new(100. + i as f32 * 320., 160.))
                            .with_size(Vec2::new(270., 320.)),
                            GuiIcon::new(urls[0].clone()),
                            GuiLoaderSettings {
                                fill: 1,
                                align: 1,
                                vertical_align: 1,
                                ..default()
                            },
                        ))
                        .id(),
                );
                state.urls.push(urls);
            }
            next = true;
        }
        2 | 4 if elapsed >= 20 => {
            let mut ready = true;
            for &owner in &state.owners {
                let Ok(view) = views.get(owner) else {
                    ready = false;
                    continue;
                };
                if !states
                    .get(view.0)
                    .is_ok_and(|state| *state == GuiLoaderState::Ready)
                {
                    ready = false;
                    continue;
                }
                let mut pending = vec![view.0];
                let mut image_count = 0;
                while let Some(entity) = pending.pop() {
                    if let Ok(image) = images.get(entity) {
                        if let Some(path) = server.get_path(image.image.id()) {
                            assert!(
                                path.to_string().starts_with("ui/Bag"),
                                "wrong package source: {path}"
                            );
                            image_count += 1;
                        }
                    }
                    if let Ok(descendants) = children.get(entity) {
                        pending.extend(descendants.iter());
                    }
                }
                assert!(image_count > 0, "loader must have rendered package content");
                assert!(runtime.store().contains(roots.get(owner).unwrap().object));
            }
            if ready {
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk("target/fairygui-demo-package-assets.png"));
                next = true;
            }
        }
        3 if elapsed >= 8 => {
            for (owner, urls) in state.owners.iter().zip(&state.urls) {
                commands
                    .entity(*owner)
                    .insert(GuiIcon::new(urls[1].clone()));
            }
            next = true;
        }
        5 if elapsed >= 8 => {
            for &owner in &state.owners {
                commands.entity(owner).despawn();
            }
            commands.entity(state.panel.unwrap()).despawn();
            next = true;
        }
        6 if elapsed >= 8 => {
            assert!(state.owners.iter().all(|owner| roots.get(*owner).is_err()));
            println!(
                "package asset smoke PASSED: registered duplicate package selection, image/movie/component rendering, ID/name URLs, ready states and disposal"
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
