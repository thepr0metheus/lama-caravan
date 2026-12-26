//! What the controller answers, by topic.

pub mod agent_access;
mod agent_assembly;
mod agent_cells;
mod agent_engine_ids;
mod agent_models;
mod agent_params;
mod agent_tools;
mod agent_weights;
pub mod aliases;
pub mod asked;
pub mod auth;
pub mod cells;
pub mod cloud;
pub mod engine_ids;
pub mod engine_installs;
pub mod engine_moves;
pub mod fleet;
pub mod health;
pub mod hf;
pub mod journal;
pub mod launch_sets;
pub mod machine_runs;
pub mod model_fits;
pub mod models;
pub mod on_demand;
pub mod pages;
pub mod pools;
pub mod proxies;
pub mod runner_presets;
pub mod system;
pub mod topology;
#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod viewer {
    mod tests;
}
pub(crate) mod weight_endings;

use crate::web::RouteTable;

/// The whole table.
pub struct AllRoutes;

impl AllRoutes {
    /// Every route. A path twice is said at the start.
    pub fn table() -> Result<RouteTable, String> {
        let mut table = RouteTable::default();
        table.add_prefix(system::SystemRoutes::MONITOR, system::SystemRoutes::monitor);
        table.add_files("/js/", pages::PageRoutes::static_subdir);
        table.add_files("/css/", pages::PageRoutes::static_subdir);
        for routes in [
            auth::AuthRoutes::ROUTES,
            agent_access::AgentAccessRoutes::ROUTES,
            agent_params::AgentParamRoutes::ROUTES,
            agent_engine_ids::AgentEngineIdRoutes::ROUTES,
            agent_assembly::AgentAssemblyRoutes::ROUTES,
            agent_cells::AgentCellRoutes::ROUTES,
            agent_models::AgentModelRoutes::ROUTES,
            agent_weights::AgentWeightRoutes::ROUTES,
            health::HealthRoutes::ROUTES,
            pages::PageRoutes::ROUTES,
            models::ModelRoutes::ROUTES,
            model_fits::ModelFitRoutes::ROUTES,
            model_fits::ModelFitRoutes::AGENT_ROUTES,
            runner_presets::RunnerPresetRoutes::ROUTES,
            aliases::AliasRoutes::ROUTES,
            launch_sets::LaunchSetRoutes::ROUTES,
            hf::HfRoutes::ROUTES,
            fleet::FleetRoutes::ROUTES,
            engine_ids::EngineIdRoutes::ROUTES,
            engine_moves::EngineMoveRoutes::ROUTES,
            weight_endings::WeightEndingRoutes::ROUTES,
            nominations::NominationRoutes::ROUTES,
            nomination_answers::NominationAnswerRoutes::ROUTES,
            nomination_judges::NominationJudgeRoutes::ROUTES,
            nomination_judges::NominationJudgeRoutes::JUDGE_ROUTES,
            weight_endings::WeightEndingRoutes::AGENT_ROUTES,
            nominations::NominationRoutes::AGENT_ROUTES,
            engine_installs::EngineInstallRoutes::ROUTES,
            cells::CellRoutes::ROUTES,
            on_demand::OnDemandRoutes::ROUTES,
            machine_runs::MachineRunRoutes::ROUTES,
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

mod nomination_answers;
mod nomination_judges;
mod nominations;
#[cfg(not(feature = "half_one"))]
#[cfg(test)]
#[path = "unread_lists/tests.rs"]
mod unread_lists;
#[cfg(not(feature = "half_one"))]
#[cfg(test)]
#[path = "unread_settings/tests.rs"]
mod unread_settings;
