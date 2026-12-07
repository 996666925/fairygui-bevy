use super::*;
use std::sync::Arc;

#[derive(Clone)]
pub(super) struct ResolvedTemplate {
    pub package: Arc<FuiPackage>,
    pub index: usize,
    pub url: String,
    pub handle: Handle<FuiAsset>,
}

/// Package URL selection shared by view creation, loaders and bitmap fonts.
#[derive(Clone, Copy)]
pub(super) struct PackageAssets<'a, 'r> {
    pub assets: &'a Assets<FuiAsset>,
    pub registry: &'r fairygui_core::package::PackageRegistry,
    pub handles: &'r HashMap<String, Handle<FuiAsset>>,
}
impl<'a> PackageAssets<'a, '_> {
    /// Registered packages are authoritative, including missing items/assets.
    /// Otherwise discover late-loaded assets that have not been registered yet.
    pub fn resolve(
        self,
        url: &str,
    ) -> Option<(bevy::asset::AssetId<FuiAsset>, &'a FuiAsset, usize)> {
        let rest = url.strip_prefix("ui://")?;
        let registered = if let Some((name, _)) = rest.split_once('/') {
            self.registry.get_by_name(name)
        } else {
            self.registry.get_by_id(rest.get(..8)?)
        };
        if let Some(package) = registered {
            let handle = self.handles.get(package.id())?;
            let asset = self.assets.get(handle)?;
            let index = asset.package.resolve_local_url(url)?;
            return Some((handle.id(), asset, index));
        }
        self.assets.iter().find_map(|(id, asset)| {
            let index = asset.package.resolve_local_url(url)?;
            Some((id, asset, index))
        })
    }
}

impl GuiRuntime {
    pub(super) fn package_assets<'a, 'r>(
        &'r self,
        assets: &'a Assets<FuiAsset>,
    ) -> PackageAssets<'a, 'r> {
        PackageAssets {
            assets,
            registry: &self.registry,
            handles: &self.package_handles,
        }
    }

    pub(super) fn resolve_package_asset<'a>(
        &self,
        assets: &'a Assets<FuiAsset>,
        url: &str,
    ) -> Option<(bevy::asset::AssetId<FuiAsset>, &'a FuiAsset, usize)> {
        self.package_assets(assets).resolve(url)
    }

    /// Resolve a local resource name or either native ui:// URL form. Pool
    /// identities always use package/item IDs, independent of the input alias.
    pub(super) fn resolve_template(
        &self,
        default: &FuiPackage,
        reference: &str,
    ) -> Option<ResolvedTemplate> {
        let (package, index) = if reference.starts_with("ui://") {
            if let Some(index) = default.resolve_local_url(reference) {
                (Arc::new(default.clone()), index)
            } else {
                let (package, index) = self.registry.resolve_url(reference)?;
                (package.clone(), index)
            }
        } else if !reference.is_empty() && !reference.contains("://") {
            (
                Arc::new(default.clone()),
                default.item_index_by_name(reference)?,
            )
        } else {
            return None;
        };
        let handle = self.package_handles.get(package.id())?.clone();
        let url = format!("ui://{}{}", package.id(), package.item(index)?.id);
        Some(ResolvedTemplate {
            package,
            index,
            url,
            handle,
        })
    }

    pub(super) fn create_template(&mut self, template: &ResolvedTemplate) -> Option<GObjectId> {
        let context = self.registry.load_context(&template.package);
        self.create_template_with_context(template, &context)
    }

    pub(super) fn create_template_with_context(
        &mut self,
        template: &ResolvedTemplate,
        context: &fairygui_core::package::LoadContext,
    ) -> Option<GObjectId> {
        let object = fairygui_core::widget::create_from_package_with_registry(
            &mut self.store,
            &template.package,
            template.index,
            context,
            &self.registry,
        )
        .ok()?;
        self.object_assets.insert(object, template.handle.clone());
        self.remember_asset_tree(object, &template.handle);
        Some(object)
    }

    pub(super) fn acquire_template(&mut self, template: &ResolvedTemplate) -> Option<GObjectId> {
        if let Some(object) = self.pool.acquire_checked(&self.store, &template.url) {
            return Some(object);
        }
        self.create_template(template)
    }

    pub(super) fn resource_url_for(&self, object: GObjectId) -> Option<String> {
        let object = self.store.object(object)?;
        Some(format!(
            "ui://{}{}",
            object.source_package_id()?,
            object.package_item_id()?
        ))
    }
}
