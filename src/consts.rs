use once_cell::sync::Lazy;
use ron::extensions::Extensions;
use semver::Version;

pub static VERSION: Lazy<Version> =
    Lazy::new(|| Version::parse(env!("CARGO_PKG_VERSION")).unwrap());

pub static RON_OPTIONS: Lazy<ron::Options> = Lazy::new(|| {
    ron::Options::default().with_default_extension(
        Extensions::UNWRAP_NEWTYPES
            | Extensions::UNWRAP_VARIANT_NEWTYPES
            | Extensions::IMPLICIT_SOME,
    )
});
