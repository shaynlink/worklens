pub mod apple_container;
pub mod cargo;
pub mod gh;
pub mod git;
pub mod iac;
pub mod npm;
pub mod nx;
pub mod oci;
pub mod oasys;
pub mod pnpm;
pub mod scw;
pub mod yarn;

use crate::engines::registry::EngineRegistry;
use std::sync::Arc;

pub fn register_all(registry: &EngineRegistry) {
    registry.register(Arc::new(pnpm::PnpmEngine));
    registry.register(Arc::new(npm::NpmEngine));
    registry.register(Arc::new(yarn::YarnEngine));
    registry.register(Arc::new(cargo::CargoEngine));
    registry.register(Arc::new(nx::NxEngine));
    registry.register(Arc::new(iac::IacEngine));
    registry.register(Arc::new(git::GitEngine));
    registry.register(Arc::new(scw::ScwEngine));
    registry.register(Arc::new(gh::GhEngine));
    registry.register(Arc::new(oci::OciEngine));
    registry.register(Arc::new(apple_container::AppleContainerEngine));
    registry.register(Arc::new(oasys::OasysEngine));
}
