use bevy::asset::{AssetLoader, LoadContext, LoadedFolder};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use leafwing_manifest::manifest::Manifest;
use serde::Deserialize;
use std::any::TypeId;
use std::collections::HashSet;
use std::marker::PhantomData;
use thiserror::Error;

pub mod datapack;
mod manifests;
pub mod validate;
pub mod zip_reader;

use datapack::LoadedPacks;

pub trait RawAssetType: Asset + for<'de> Deserialize<'de> + Clone {
    const EXTENSION: &'static str;

    fn id(&self) -> &str;

    fn validate_id(&self) -> bool {
        validate::is_valid_asset_id(self.id())
    }
}

pub trait ProcessedAsset: Clone + Send + Sync + 'static {
    type Raw: RawAssetType;
    type Manifest: Resource + Manifest<Item = Self>;

    const FOLDER_NAME: &'static str;

    fn from_raw(raw: Self::Raw, asset_server: &AssetServer) -> Self;

    fn construct_raw_manifest(
        items: HashMap<String, Self::Raw>,
    ) -> <Self::Manifest as Manifest>::RawManifest;
}

struct GenericAssetLoader<T: RawAssetType>(PhantomData<T>);

impl<T: RawAssetType> Default for GenericAssetLoader<T> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<T> TypePath for GenericAssetLoader<T>
where
    T: RawAssetType + TypePath,
{
    fn type_path() -> &'static str {
        std::any::type_name::<Self>()
    }

    fn short_type_path() -> &'static str {
        std::any::type_name::<Self>()
    }
}

#[derive(Debug, Error)]
enum AssetLoaderError {
    #[error("Could not load asset: {0}")]
    Io(#[from] std::io::Error),
    #[error("Could not parse RON: {0}")]
    RonError(#[from] ron::error::SpannedError),
    #[error("Could not parse asset ID")]
    InvalidId,
}

impl<T: RawAssetType> AssetLoader for GenericAssetLoader<T> {
    type Asset = T;
    type Settings = ();
    type Error = AssetLoaderError;

    async fn load(
        &self,
        reader: &mut dyn bevy::asset::io::Reader,
        _settings: &Self::Settings,
        _load_context: &mut LoadContext<'_>,
    ) -> Result<Self::Asset, Self::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;

        let options = ron::Options::default().with_default_extension(
            ron::extensions::Extensions::UNWRAP_NEWTYPES
                | ron::extensions::Extensions::UNWRAP_VARIANT_NEWTYPES
                | ron::extensions::Extensions::IMPLICIT_SOME,
        );

        let asset: T = options.from_bytes(&bytes)?;

        if !asset.validate_id() {
            return Err(AssetLoaderError::InvalidId);
        }

        Ok(asset)
    }

    fn extensions(&self) -> &[&str] {
        &[T::EXTENSION]
    }
}

#[derive(Resource, Default)]
struct AssetLoadingTracker {
    loading: HashSet<TypeId>,
    processing: HashSet<TypeId>,
}

impl AssetLoadingTracker {
    fn start_loading<T: 'static>(&mut self) {
        self.loading.insert(TypeId::of::<T>());
    }

    fn start_processing<T: 'static>(&mut self) {
        self.loading.remove(&TypeId::of::<T>());
        self.processing.insert(TypeId::of::<T>());
    }

    fn mark_ready<T: 'static>(&mut self) {
        self.processing.remove(&TypeId::of::<T>());
    }

    fn all_ready(&self) -> bool {
        self.loading.is_empty() && self.processing.is_empty()
    }
}

#[derive(Resource)]
struct FoldersLoading<T: ProcessedAsset>(Vec<Handle<LoadedFolder>>, PhantomData<T>);

fn load_assets<T: ProcessedAsset>(
    datapacks: Res<LoadedPacks>,
    asset_server: Res<AssetServer>,
    mut commands: Commands,
    mut tracker: ResMut<AssetLoadingTracker>,
) where
    T::Raw: Asset,
{
    let folder_handles: Vec<_> = datapacks
        .0
        .iter()
        .map(|dp| {
            let path = if dp.id == "default" {
                format!("data/{}", T::FOLDER_NAME)
            } else {
                format!("{}://data/{}", dp.id, T::FOLDER_NAME)
            };
            asset_server.load_folder(path)
        })
        .collect();

    commands.insert_resource(FoldersLoading::<T>(folder_handles, PhantomData));
    tracker.start_loading::<T>();
}

fn process_assets<T: ProcessedAsset>(
    folders: Res<Assets<LoadedFolder>>,
    raw_assets: Res<Assets<T::Raw>>,
    asset_folders: Option<Res<FoldersLoading<T>>>,
    mut tracker: ResMut<AssetLoadingTracker>,
    mut asset_loading_state: ResMut<NextState<AssetLoadingState>>,
    mut commands: Commands,
) where
    T::Raw: Asset,
    T::Manifest: Manifest<Item = T>,
{
    let Some(asset_folders) = asset_folders else {
        return;
    };

    let all_loaded = asset_folders
        .0
        .iter()
        .all(|handle| folders.get(handle).is_some());

    if !all_loaded {
        if tracker.loading.contains(&TypeId::of::<T>()) {
            tracker.start_processing::<T>();
        }
        return;
    }

    let raw_items: HashMap<String, T::Raw> = asset_folders
        .0
        .iter()
        .filter_map(|handle| folders.get(handle))
        .flat_map(|folder| folder.handles.iter().cloned())
        .map(|h| {
            let typed = h.typed();
            raw_assets.get(&typed).unwrap()
        })
        .map(|asset| (asset.id().to_owned(), asset.clone()))
        .collect();

    let raw_manifest = T::construct_raw_manifest(raw_items);

    commands.queue(|world: &mut World| {
        let manifest = T::Manifest::from_raw_manifest(raw_manifest, world)
            .expect("Manifest conversion failed");
        world.insert_resource(manifest);
    });

    commands.remove_resource::<FoldersLoading<T>>();
    tracker.mark_ready::<T>();

    if tracker.all_ready() {
        asset_loading_state.set(AssetLoadingState::Ready);
    }
}

pub struct ManifestLoaderPlugin<T: ProcessedAsset>
where
    T::Raw: TypePath,
{
    _phantom: PhantomData<T>,
}

impl<T: ProcessedAsset> Default for ManifestLoaderPlugin<T>
where
    T::Raw: TypePath,
{
    fn default() -> Self {
        Self {
            _phantom: PhantomData,
        }
    }
}

impl<T: ProcessedAsset> Plugin for ManifestLoaderPlugin<T>
where
    T::Raw: TypePath,
    T::Manifest: Manifest<Item = T>,
{
    fn build(&self, app: &mut App) {
        app.init_asset::<T::Raw>()
            .init_asset_loader::<GenericAssetLoader<T::Raw>>()
            .add_systems(OnEnter(AssetLoadingState::Loading), load_assets::<T>)
            .add_systems(
                Update,
                process_assets::<T>.run_if(in_state(AssetLoadingState::Loading)),
            );
    }
}

#[derive(States, Default, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub enum AssetLoadingState {
    #[default]
    Loading,
    Ready,
}

pub struct AssetLoaderPlugin;

impl Plugin for AssetLoaderPlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<AssetLoadingState>()
            .init_resource::<AssetLoadingTracker>()
            .add_plugins((
                ManifestLoaderPlugin::<manifests::Tower>::default(),
                ManifestLoaderPlugin::<manifests::Enemy>::default(),
            ));
    }
}

#[macro_export]
macro_rules! define_asset {
    (
        $raw_name:ident {
            $(
                $raw_field:ident: $raw_ty:ty
            ),* $(,)?
        }
        $proc_name:ident {
            $(
                $proc_field:ident: $proc_ty:ty
            ),* $(,)?
        }
        extension = $ext:literal,
        folder_path = $folder:literal,

        fn convert($raw:ident, $asset_server:ident) -> Self $body:block
    ) => {
        paste::paste! {
            #[derive(Asset, TypePath, Debug, Deserialize, Clone)]
            pub struct $raw_name {
                $(
                    pub $raw_field: $raw_ty,
                )*
            }

            #[derive(Debug, Clone)]
            pub struct $proc_name {
                $(
                    pub $proc_field: $proc_ty,
                )*
            }

            #[derive(Debug, Clone, Deserialize, Asset, TypePath)]
            pub struct [<$raw_name Manifest>] {
                pub [<$proc_name:lower _map>]: HashMap<String, $raw_name>,
            }

            #[derive(Debug, Resource)]
            pub struct [<$proc_name Manifest>] {
                pub [<$proc_name:lower _map>]: HashMap<Id<$proc_name>, $proc_name>,
            }

            impl RawAssetType for $raw_name {
                const EXTENSION: &'static str = $ext;

                fn id(&self) -> &str {
                    &self.id
                }
            }

            impl ProcessedAsset for $proc_name {
                type Raw = $raw_name;
                type Manifest = [<$proc_name Manifest>];

                const FOLDER_NAME: &'static str = $folder;

                fn from_raw($raw: Self::Raw, $asset_server: &AssetServer) -> Self
                    $body

                fn construct_raw_manifest(
                    items: HashMap<String, Self::Raw>,
                ) -> <Self::Manifest as Manifest>::RawManifest {
                    [<$raw_name Manifest>] {
                        [<$proc_name:lower _map>]: items,
                    }
                }
            }

            impl Manifest for [<$proc_name Manifest>] {
                type Item = $proc_name;
                type RawItem = $raw_name;
                type RawManifest = [<$raw_name Manifest>];
                type ConversionError = std::convert::Infallible;

                const FORMAT: leafwing_manifest::manifest::ManifestFormat =
                    leafwing_manifest::manifest::ManifestFormat::Custom;

                fn get(&self, id: Id<$proc_name>) -> Option<&Self::Item> {
                    self.[<$proc_name:lower _map>].get(&id)
                }

                fn from_raw_manifest(
                    raw_manifest: Self::RawManifest,
                    world: &mut World,
                ) -> Result<Self, Self::ConversionError> {
                    let asset_server = world.resource::<AssetServer>();

                    let [<$proc_name:lower _map>]: HashMap<_, _> = raw_manifest
                        .[<$proc_name:lower _map>]
                        .into_iter()
                        .map(|(_filename, $raw)| {
                            let processed = $proc_name::from_raw($raw.clone(), asset_server);
                            let id = Id::from_name(&$raw.id);
                            (id, processed)
                        })
                        .collect();

                    Ok([<$proc_name Manifest>] { [<$proc_name:lower _map>] })
                }
            }
        }
    };
}
