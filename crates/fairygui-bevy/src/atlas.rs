//! Laya `.atlas` resources used by external HTML/UBB images.
use std::sync::Arc;

use bevy::{
    asset::{AssetLoader, io::Reader},
    ecs::system::SystemParam,
    prelude::*,
};
use serde_json::Value;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AtlasFrame {
    pub page: usize,
    pub rect: Rect,
    pub offset: Vec2,
    pub source: Vec2,
}

#[derive(Debug)]
pub(crate) struct AtlasData {
    pub scale: f32,
    pub frames: Vec<AtlasFrame>,
    pub interval: f64,
    pub repeat_delay: f64,
    pub wrap: u8,
    pub delays: Vec<f64>,
}

/// A loaded LayaAir JSON atlas. Text images retain this asset and its page images.
/// The FairyGUI plugin installs its loader for the `atlas` extension.
#[derive(Asset, TypePath, Debug, Clone)]
pub struct LayaAtlas {
    #[dependency]
    pub(crate) pages: Vec<Handle<Image>>,
    pub(crate) data: Arc<AtlasData>,
}

/// JSON or image-path errors while reading a Laya atlas.
#[derive(Debug, thiserror::Error)]
pub enum AtlasLoadError {
    #[error("failed to read atlas: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid atlas JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid atlas: {0}")]
    Invalid(String),
}

#[derive(Default, Debug, TypePath)]
pub struct LayaAtlasLoader;

impl AssetLoader for LayaAtlasLoader {
    type Asset = LayaAtlas;
    type Settings = ();
    type Error = AtlasLoadError;
    async fn load(
        &self,
        reader: &mut dyn Reader,
        _: &(),
        ctx: &mut bevy::asset::LoadContext<'_>,
    ) -> Result<LayaAtlas, AtlasLoadError> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let (data, pages) = parse(&bytes)?;
        let mut textures = Vec::new();
        for page in pages {
            let path = if let Some(page) = page {
                ctx.path()
                    .resolve_embed_str(&page)
                    .map_err(|error| AtlasLoadError::Invalid(error.to_string()))?
            } else {
                let path = ctx.path().path().with_extension("png");
                bevy::asset::AssetPath::from(path).with_source(ctx.path().source().clone_owned())
            };
            textures.push(ctx.load(path));
        }
        Ok(LayaAtlas {
            pages: textures,
            data: Arc::new(data),
        })
    }
    fn extensions(&self) -> &[&str] {
        &["atlas"]
    }
}

fn number(value: Option<&Value>, default: f64) -> f64 {
    value
        .and_then(|v| v.as_f64().or_else(|| v.as_str()?.parse().ok()))
        .filter(|v| v.is_finite())
        .unwrap_or(default)
}

pub(crate) fn parse(bytes: &[u8]) -> Result<(AtlasData, Vec<Option<String>>), AtlasLoadError> {
    let root: Value = serde_json::from_slice(bytes)?;
    let meta = &root["meta"];
    let pages = meta["image"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map_or_else(
            || vec![None],
            |s| s.split(',').map(|s| Some(s.to_owned())).collect(),
        );
    let scale = number(meta.get("scale"), 1.);
    if scale <= 0. {
        return Err(AtlasLoadError::Invalid(
            "meta.scale must be positive".into(),
        ));
    }
    let values: Vec<&Value> = match &root["frames"] {
        Value::Object(values) => {
            let mut values: Vec<_> = values.iter().enumerate().collect();
            // JS for..in enumerates array-index keys first, in numeric order.
            values.sort_by_key(|(order, (key, _))| {
                let index = key
                    .parse::<u32>()
                    .ok()
                    .filter(|index| *index < u32::MAX && index.to_string() == **key);
                index.map_or((1, *order as u64), |index| (0, index as u64))
            });
            values.into_iter().map(|(_, (_, value))| value).collect()
        }
        Value::Array(values) => values.iter().collect(),
        _ => {
            return Err(AtlasLoadError::Invalid(
                "frames must be an object or array".into(),
            ));
        }
    };
    let mut frames = Vec::new();
    for value in values {
        let frame = &value["frame"];
        let page = number(frame.get("idx"), 0.).max(0.) as usize;
        if page >= pages.len() {
            continue;
        }
        let extent = |key| number(frame.get(key), 0.).max(0.) as f32;
        let (x, y, w, h) = (extent("x"), extent("y"), extent("w"), extent("h"));
        let size = &value["sourceSize"];
        let logical = |key, fallback| {
            let value = number(size.get(key), fallback);
            (if value == 0. { fallback } else { value }).max(0.) as f32 / scale as f32
        };
        let source = Vec2::new(logical("w", w as f64), logical("h", h as f64));
        let trim = &value["spriteSourceSize"];
        frames.push(AtlasFrame {
            page,
            rect: Rect::new(x, y, x + w, y + h),
            offset: Vec2::new(
                number(trim.get("x"), 0.) as f32,
                number(trim.get("y"), 0.) as f32,
            ) / scale as f32,
            source,
        });
    }
    let animation = &root["animation"];
    Ok((
        AtlasData {
            scale: scale as f32,
            frames,
            interval: number(animation.get("interval"), 50.).max(0.),
            repeat_delay: number(animation.get("repeatDelay"), 0.).max(0.),
            wrap: number(animation.get("wrapMode"), 0.) as u8,
            delays: animation["frameDelays"]
                .as_array()
                .map_or_else(Vec::new, |values| {
                    values.iter().map(|v| number(Some(v), 0.)).collect()
                }),
        },
        pages,
    ))
}

/// Asset inputs shared by inline-image materialization systems.
#[doc(hidden)]
#[derive(SystemParam)]
pub struct InlineAssets<'w> {
    images: Res<'w, Assets<Image>>,
    atlases: Option<Res<'w, Assets<LayaAtlas>>>,
}
impl std::fmt::Debug for InlineAssets<'_> {
    fn fmt(&self, fmt: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fmt.debug_struct("InlineAssets").finish_non_exhaustive()
    }
}
impl InlineAssets<'_> {
    pub(crate) fn resources(&self) -> ImageResources<'_> {
        ImageResources {
            images: &self.images,
            atlases: self.atlases.as_deref(),
        }
    }
}
#[derive(Clone, Copy)]
pub(crate) struct ImageResources<'a> {
    pub images: &'a Assets<Image>,
    pub atlases: Option<&'a Assets<LayaAtlas>>,
}
impl<'a> From<&'a Assets<Image>> for ImageResources<'a> {
    fn from(images: &'a Assets<Image>) -> Self {
        Self {
            images,
            atlases: None,
        }
    }
}
pub(crate) fn is_atlas(source: &str) -> bool {
    bevy::asset::AssetPath::try_parse(source)
        .ok()
        .and_then(|path| {
            path.path()
                .extension()
                .map(|ext| ext.eq_ignore_ascii_case("atlas"))
        })
        .unwrap_or(false)
}

/// Compare immutable asset generations without copying all frame rectangles.
#[derive(Debug, Clone)]
pub(crate) struct AtlasVersion(pub Arc<AtlasData>);
impl PartialEq for AtlasVersion {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
impl Eq for AtlasVersion {}

impl LayaAtlas {
    pub(crate) fn ready(&self, present: impl Fn(&Handle<Image>) -> bool) -> bool {
        !self.data.frames.is_empty() && self.pages.iter().all(present)
    }
    pub(crate) fn geometry(&self, frame: usize, size: Vec2) -> (Vec2, Vec2) {
        let frame = &self.data.frames[frame];
        let scale = Vec2::new(
            if frame.source.x > 0. {
                size.x / frame.source.x
            } else {
                0.
            },
            if frame.source.y > 0. {
                size.y / frame.source.y
            } else {
                0.
            },
        );
        (
            frame.offset * scale,
            frame.rect.size() / self.data.scale * scale,
        )
    }
}

#[derive(Component, Debug)]
pub(crate) struct InlineAtlasPlayer {
    owner: fairygui_core::GObjectId,
    atlas: LayaAtlas,
    pub(crate) frame: usize,
    reversed: bool,
    elapsed: f64,
    size: Vec2,
    // Bitmap quads are positioned in their owner's canvas. Ordinary quads use
    // InlineImage's paragraph anchor and need only a trim offset.
    origin: Option<Vec2>,
}
impl InlineAtlasPlayer {
    pub(crate) fn new(
        owner: fairygui_core::GObjectId,
        atlas: LayaAtlas,
        size: Vec2,
        origin: Option<Vec2>,
    ) -> Self {
        let reversed = atlas.data.wrap == 1;
        let frame = if reversed {
            atlas.data.frames.len() - 1
        } else {
            0
        };
        Self {
            owner,
            atlas,
            frame,
            reversed,
            elapsed: 0.,
            size,
            origin,
        }
    }
    fn advance(&mut self, dt: f32) -> bool {
        if !dt.is_finite() || dt < 0. {
            return false;
        }
        let data = &self.atlas.data;
        let mut duration = data.interval;
        if self.reversed {
            duration += if self.frame > 0 {
                data.delays.get(self.frame - 1).copied().unwrap_or(0.)
            } else {
                data.repeat_delay
            };
        } else {
            duration += data.delays.get(self.frame).copied().unwrap_or(0.);
            if self.frame == data.frames.len() - 1 {
                duration += data.repeat_delay;
            }
        }
        self.elapsed += (f64::from(dt) * 1000.).min(100.);
        if self.elapsed < duration {
            return false;
        }
        self.elapsed = (self.elapsed - duration).min(data.interval);
        if self.reversed {
            if self.frame > 0 {
                self.frame -= 1;
            } else if data.wrap == 2 {
                self.reversed = false;
                self.frame = 1.min(data.frames.len() - 1);
            } else {
                self.frame = data.frames.len() - 1;
            }
        } else if self.frame + 1 < data.frames.len() {
            self.frame += 1;
        } else if data.wrap == 2 {
            self.reversed = true;
            self.frame = data.frames.len().saturating_sub(2);
        } else {
            self.frame = 0;
        }
        true
    }
    pub(crate) fn apply(&self, image: &mut ImageNode) -> (Vec2, Vec2) {
        let frame = &self.atlas.data.frames[self.frame];
        image.image = self.atlas.pages[frame.page].clone();
        image.rect = Some(frame.rect);
        self.atlas.geometry(self.frame, self.size)
    }
}

pub(crate) fn advance(
    runtime: NonSend<crate::GuiRuntime>,
    time: Res<Time>,
    mut players: Query<(
        &mut InlineAtlasPlayer,
        &mut ImageNode,
        &mut Node,
        Option<&mut crate::runtime::InlineImage>,
    )>,
) {
    for (mut player, mut image, mut node, inline) in &mut players {
        if !runtime.store().is_on_stage(player.owner) || !player.advance(time.delta_secs()) {
            continue;
        }
        let (offset, size) = player.apply(&mut image);
        node.width = Val::Px(size.x);
        node.height = Val::Px(size.y);
        if let Some(mut inline) = inline {
            inline.offset = offset + Vec2::new(if player.size.x > 0. { 1. } else { 0. }, 0.);
            inline.size = size;
        } else if let Some(origin) = player.origin {
            node.left = Val::Px(origin.x + offset.x);
            node.top = Val::Px(origin.y + offset.y);
        }
    }
}
