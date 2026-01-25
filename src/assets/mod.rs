use bevy::asset::{AssetLoader, LoadContext, LoadedFolder};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::any::TypeId;
use std::collections::HashSet;
use std::marker::PhantomData;
use thiserror::Error;

pub mod datapack;
mod manifests;
pub mod validate;
pub mod zip_reader;

use datapack::LoadedPacks;

pub trait RawAssetType: Asset + Serialize + for<'de> Deserialize<'de> + Clone {
    const EXTENSION: &'static str;

    fn id(&self) -> &str;

    fn validate_id(&self) -> bool {
        validate::is_valid_asset_id(self.id())
    }
}

pub trait ProcessedAsset: Clone + Send + Sync + 'static {
    type Raw: RawAssetType;
    type Manifest: Resource + FromRawManifest<Self>;
    type RawManifest: RawManifestType<Self> + Send;

    const FOLDER_NAME: &'static str;

    fn from_raw(raw: Self::Raw, asset_server: &AssetServer) -> Self;
}

pub trait RawManifestType<T: ProcessedAsset>: Sized {
    fn new(items: HashMap<String, T::Raw>) -> Self;
}

pub trait FromRawManifest<T: ProcessedAsset>: Sized {
    fn from_raw_manifest(
        raw: T::RawManifest,
        world: &mut World,
    ) -> Result<Self, std::convert::Infallible>;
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

    let raw_manifest = T::RawManifest::new(
        asset_folders
            .0
            .iter()
            .filter_map(|handle| folders.get(handle))
            .flat_map(|folder| folder.handles.iter().cloned())
            .map(|h| {
                let typed = h.typed();
                raw_assets.get(&typed).unwrap()
            })
            .map(|asset| (asset.id().to_owned(), asset.clone()))
            .collect(),
    );

    commands.queue(|world: &mut World| {
        let manifest = T::Manifest::from_raw_manifest(raw_manifest, world).unwrap();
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
            .add_plugins(ManifestLoaderPlugin::<manifests::Tower>::default());
    }
}
