//! What the controller answers, by topic.

pub mod agent_access;
mod agent_assembly;
mod agent_cells;
mod agent_engine_ids;
mod agent_engines;
mod agent_models;
mod agent_params;
mod agent_tools;
mod agent_weights;
pub mod aliases;
pub mod asked;
pub mod auth;
pub mod benchmarks;
pub mod cells;
pub mod cloud;
pub mod comments;
pub mod engine_copies;
pub mod engine_ids;
pub mod engine_installs;
pub mod fleet;
pub mod health;
pub mod hf;
pub mod journal;
pub mod launch_sets;
pub mod model_fits;
pub mod models;
pub mod on_demand;
pub mod pages;
pub mod pools;
pub mod proxies;
pub mod runner_presets;
pub mod system;
pub mod topology;
pub(crate) mod weight_endings;

use crate::web::RouteTable;

/// The whole table.
pub struct AllRoutes;

impl AllRoutes {
    /// Every route. A path twice is said at the start.
    pub fn table() -> Result<RouteTable, String> {
        let mut table = RouteTable::default();
        table.add_prefix("/api/monitor/", system::SystemRoutes::monitor);
        table.add_prefix("/js/", pages::PageRoutes::static_subdir);
        table.add_prefix("/css/", pages::PageRoutes::static_subdir);
        table.add_prefix("/img/", pages::PageRoutes::static_subdir);
        for routes in [
            auth::AuthRoutes::ROUTES,
            agent_access::AgentAccessRoutes::ROUTES,
            agent_params::AgentParamRoutes::ROUTES,
            agent_engine_ids::AgentEngineIdRoutes::ROUTES,
            agent_assembly::AgentAssemblyRoutes::ROUTES,
            agent_cells::AgentCellRoutes::ROUTES,
            agent_models::AgentModelRoutes::ROUTES,
            agent_weights::AgentWeightRoutes::ROUTES,
            agent_engines::AgentEngineRoutes::ROUTES,
            health::HealthRoutes::ROUTES,
            pages::PageRoutes::ROUTES,
            benchmarks::BenchRoutes::ROUTES,
            models::ModelRoutes::ROUTES,
            model_fits::ModelFitRoutes::ROUTES,
            model_fits::ModelFitRoutes::AGENT_ROUTES,
            runner_presets::RunnerPresetRoutes::ROUTES,
            aliases::AliasRoutes::ROUTES,
            launch_sets::LaunchSetRoutes::ROUTES,
            comments::CommentRoutes::ROUTES,
            hf::HfRoutes::ROUTES,
            fleet::FleetRoutes::ROUTES,
            engine_ids::EngineIdRoutes::ROUTES,
            weight_endings::WeightEndingRoutes::ROUTES,
            weight_endings::WeightEndingRoutes::AGENT_ROUTES,
            engine_installs::EngineInstallRoutes::ROUTES,
            engine_copies::EngineCopyRoutes::ROUTES,
            cells::CellRoutes::ROUTES,
            on_demand::OnDemandRoutes::ROUTES,
            topology::TopologyRoutes::ROUTES,
            pools::PoolRoutes::ROUTES,
            cloud::CloudRoutes::ROUTES,
            proxies::ProxyRoutes::ROUTES,
            system::SystemRoutes::ROUTES,
            journal::JournalRoutes::ROUTES,
        ] {
            table.add(routes)?;
        }
        Ok(table)
    }
}
