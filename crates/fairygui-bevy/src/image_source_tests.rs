use super::*;
use crate::prelude::*;

// Two exports keep the same package/item IDs but place images differently.
// Keep the fixture uncompressed so no test-only compression dependency is needed.
fn package(offset: i32) -> FuiPackage {
    fn short(out: &mut Vec<u8>, value: u16) {
        out.extend(value.to_be_bytes());
    }
    fn int(out: &mut Vec<u8>, value: i32) {
        out.extend(value.to_be_bytes());
    }
    let names = ["atlas", "atlas0.png", "stretch", "sliced", "tiled"];
    let mut strings = Vec::new();
    int(&mut strings, names.len() as i32);
    for name in names {
        short(&mut strings, name.len() as u16);
        strings.extend(name.as_bytes());
    }
    let mut items = Vec::new();
    short(&mut items, 4);
    for kind in 0..4 {
        let mut item = Vec::new();
        item.push(if kind == 0 { 4 } else { 0 });
        let name = if kind == 0 { 0 } else { kind + 1 };
        for value in [name, name, 65534, if kind == 0 { 1 } else { 65534 }] {
            short(&mut item, value);
        }
        item.push(1);
        int(&mut item, 40);
        int(&mut item, 20);
        if kind != 0 {
            item.push((kind - 1) as u8);
            if kind == 2 {
                for value in [4, 3, 28, 12, 0] {
                    int(&mut item, value);
                }
            }
            item.push(1);
        }
        short(&mut item, 65534);
        item.extend([0, 0]);
        int(&mut items, item.len() as i32);
        items.extend(item);
    }
    let mut sprites = Vec::new();
    short(&mut sprites, 3);
    for name in 2..5 {
        let mut sprite = Vec::new();
        short(&mut sprite, name);
        short(&mut sprite, 0);
        for value in [offset + name as i32, offset + 7, 40, 20] {
            int(&mut sprite, value);
        }
        sprite.extend([0, 0]);
        short(&mut sprites, sprite.len() as u16);
        sprites.extend(sprite);
    }
    let blocks = [vec![0, 0, 0, 0], items, sprites, vec![0, 0], strings];
    let mut body = vec![5, 0];
    let mut offset = 22;
    for block in &blocks {
        int(&mut body, offset);
        offset += block.len() as i32;
    }
    for block in blocks {
        body.extend(block);
    }
    let mut bytes = b"FGUI".to_vec();
    int(&mut bytes, 2);
    bytes.push(0);
    for name in ["imgcopy1", "ImageCopies"] {
        short(&mut bytes, name.len() as u16);
        bytes.extend(name.as_bytes());
    }
    bytes.extend([0; 20]);
    bytes.extend(body);
    FuiPackage::parse("ImageCopies", &bytes).unwrap()
}

#[test]
fn image_fill_edits_keep_the_instantiated_package_texture_slice_and_grid() {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        FairyGuiPlugin,
    ))
    .init_resource::<ButtonInput<MouseButton>>()
    .add_message::<bevy::input::mouse::MouseWheel>();
    let first = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .add(FuiAsset {
            package: package(0),
            res_key: "first/ImageCopies".into(),
        });
    let second = app
        .world_mut()
        .resource_mut::<Assets<FuiAsset>>()
        .add(FuiAsset {
            package: package(90),
            res_key: "second/ImageCopies".into(),
        });
    let assets = app.world().resource::<Assets<FuiAsset>>();
    let (first_in_assets, _) = assets.iter().next().unwrap();
    let (source, other_handle) = if first_in_assets == first.id() {
        (second, first)
    } else {
        (first, second)
    };
    let source_package = assets.get(&source).unwrap().package.clone();
    let expected_path = assets
        .get(&source)
        .unwrap()
        .resolve_asset_path("ImageCopies_atlas0.png");
    // Deliberately register another copy first: a GImage retains its own export.
    let other_package = assets.get(&other_handle).unwrap().package.clone();
    app.world_mut()
        .non_send_mut::<GuiRuntime>()
        .register_package(other_handle, &other_package);
    for name in ["stretch", "sliced", "tiled"] {
        let owner = app
            .world_mut()
            .spawn(GuiView::from_package(source.clone(), name))
            .id();
        app.update();
        let view = app.world().get::<GuiReady>(owner).unwrap().0;
        let index = source_package.item_index_by_name(name).unwrap();
        let sprite = source_package.sprite_for(index).unwrap();
        let item = source_package.item(index).unwrap();
        let texture = app.world().get::<ImageNode>(view).unwrap().image.clone();
        let expected = backend::image_for(
            sprite,
            texture.clone(),
            item.scale9_grid,
            item.scale_by_tile,
        );
        for amount in [0.75, 0.25, 1.] {
            app.world_mut()
                .get_mut::<GuiImageFill>(view)
                .unwrap()
                .method = FillMethod::Horizontal;
            app.world_mut()
                .get_mut::<GuiImageFill>(view)
                .unwrap()
                .amount = amount;
            app.update();
            let image = app.world().get::<ImageNode>(view).unwrap();
            assert_eq!(image.image, texture);
            assert_eq!(
                image.rect, expected.rect,
                "{name}: slice must stay with its original atlas"
            );
            assert_eq!(image.image_mode, expected.image_mode);
            assert_eq!(
                app.world()
                    .resource::<AssetServer>()
                    .get_path(image.image.id())
                    .unwrap()
                    .to_string(),
                expected_path
            );
            if let Some(grid) = app.world().get::<crate::image_fill::ImageGrid>(view) {
                assert_eq!(grid.source, Vec2::new(40., 20.));
                assert_eq!(grid.grid, item.scale9_grid.unwrap());
            }
        }
    }
}
